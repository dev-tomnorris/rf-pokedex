use crate::live_rtl433::{LiveObservation, MAX_DURATION_SECONDS};
use crate::receiver_discovery::ReceiverDescriptor;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tauri::State;

const SCHEMA_VERSION: i32 = 2;
const BUSY_TIMEOUT: Duration = Duration::from_secs(2);
const MAX_DIAGNOSTIC_BYTES: usize = 8 * 1024;
const MAX_DIAGNOSTICS: usize = 32;

#[derive(Debug, Clone)]
pub struct JournalStore {
    path: Arc<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalSession {
    pub run_id: String,
    pub source_kind: String,
    pub created_at_ms: i64,
    pub started_at_ms: Option<i64>,
    pub ended_at_ms: Option<i64>,
    pub decoder_name: String,
    pub decoder_version: Option<String>,
    pub configured_frequency_hz: i64,
    pub max_duration_seconds: i64,
    pub listening_duration_ms: Option<i64>,
    pub receiver_snapshot: ReceiverDescriptor,
    pub outcome: Option<String>,
    pub exit_code: Option<i32>,
    pub observation_count: i64,
    pub diagnostics: Vec<JournalDiagnostic>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalDiagnostic {
    pub source: String,
    pub message: String,
    pub recorded_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalObservation {
    pub observation_id: String,
    pub session_id: String,
    pub line_number: i64,
    pub raw_json: String,
    pub fields: serde_json::Value,
    pub source_kind: String,
    pub receipt_timestamp_ms: i64,
    pub decoder_timestamp: Option<serde_json::Value>,
    pub model: Option<String>,
    pub protocol: Option<serde_json::Value>,
    pub configured_frequency_hz: i64,
    pub reported_frequency: Option<serde_json::Value>,
    pub reported_rssi: Option<serde_json::Value>,
    pub reported_snr: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalSessionDetail {
    pub session: JournalSession,
    pub observations: Vec<JournalObservation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Discovery {
    pub discovery_id: String,
    pub title: String,
    pub note: Option<String>,
    pub evidence_label: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub observation_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveryDetail {
    pub discovery: Discovery,
    pub observations: Vec<JournalObservation>,
}

impl JournalStore {
    pub fn open(path: PathBuf) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("could not create journal directory: {error}"))?;
        }
        let store = Self {
            path: Arc::new(path),
        };
        store.with_connection(|connection| {
            migrate(connection)?;
            recover_incomplete(connection)?;
            Ok(())
        })?;
        Ok(store)
    }

    #[cfg(test)]
    pub fn open_for_test(path: PathBuf) -> Result<Self, String> {
        Self::open(path)
    }

    fn with_connection<T>(
        &self,
        operation: impl FnOnce(&Connection) -> Result<T, String>,
    ) -> Result<T, String> {
        let connection = Connection::open(self.path.as_path()).map_err(db_error)?;
        connection.busy_timeout(BUSY_TIMEOUT).map_err(db_error)?;
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(db_error)?;
        operation(&connection)
    }

    pub fn create_session(
        &self,
        run_id: &str,
        receiver: &ReceiverDescriptor,
        created_at_ms: i64,
    ) -> Result<(), String> {
        let receiver_json = serde_json::to_string(receiver)
            .map_err(|error| format!("could not encode receiver snapshot: {error}"))?;
        self.with_connection(|connection| connection.execute(
            "INSERT INTO sessions (run_id, source_kind, created_at_ms, decoder_name, configured_frequency_hz, max_duration_seconds, receiver_snapshot_json) VALUES (?1, 'rtl_433_live', ?2, 'rtl_433', ?3, ?4, ?5)",
            params![run_id, created_at_ms, 433_920_000_i64, MAX_DURATION_SECONDS as i64, receiver_json],
        ).map(|_| ()).map_err(db_error))
    }

    pub fn mark_started(
        &self,
        run_id: &str,
        decoder_version: &str,
        receiver: &ReceiverDescriptor,
        started_at_ms: i64,
    ) -> Result<(), String> {
        let receiver_json = serde_json::to_string(receiver)
            .map_err(|error| format!("could not encode receiver snapshot: {error}"))?;
        self.with_connection(|connection| connection.execute(
            "UPDATE sessions SET started_at_ms = ?2, decoder_version = ?3, receiver_snapshot_json = ?4 WHERE run_id = ?1",
            params![run_id, started_at_ms, decoder_version, receiver_json],
        ).map(|_| ()).map_err(db_error))
    }

    pub fn record_observation(&self, observation: &LiveObservation) -> Result<(), String> {
        let fields = serde_json::to_string(&observation.fields)
            .map_err(|error| format!("could not encode observation fields: {error}"))?;
        let observation_id = format!("{}:{}", observation.run_id, observation.line_number);
        self.with_connection(|connection| connection.execute(
            "INSERT OR IGNORE INTO observations (observation_id, session_id, line_number, raw_json, fields_json, source_kind, receipt_timestamp_ms, decoder_timestamp_json, model, protocol_json, configured_frequency_hz, reported_frequency_json, reported_rssi_json, reported_snr_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![observation_id, observation.run_id, observation.line_number as i64, observation.raw_json, fields, observation.source_kind, observation.receipt_timestamp_ms as i64, json_text(&observation.decoder_timestamp)?, observation.model, json_text(&observation.protocol)?, observation.configured_frequency_hz as i64, json_text(&observation.reported_frequency)?, json_text(&observation.reported_rssi)?, json_text(&observation.reported_snr)?],
        ).map(|_| ()).map_err(db_error))
    }

    pub fn record_diagnostic(
        &self,
        run_id: &str,
        source: &str,
        message: &str,
        recorded_at_ms: i64,
    ) -> Result<(), String> {
        let message = truncate(message, MAX_DIAGNOSTIC_BYTES);
        self.with_connection(|connection| connection.execute(
            "INSERT INTO session_diagnostics (session_id, source, message, recorded_at_ms) SELECT ?1, ?2, ?3, ?4 WHERE (SELECT COUNT(*) FROM session_diagnostics WHERE session_id = ?1) < ?5",
            params![run_id, source, message, recorded_at_ms, MAX_DIAGNOSTICS as i64],
        ).map(|_| ()).map_err(db_error))
    }

    pub fn finish_session(
        &self,
        run_id: &str,
        outcome: &str,
        exit_code: Option<i32>,
        ended_at_ms: i64,
        diagnostic_tail: &[String],
    ) -> Result<(), String> {
        self.with_connection(|connection| {
            let started: Option<i64> = connection.query_row("SELECT started_at_ms FROM sessions WHERE run_id = ?1", params![run_id], |row| row.get(0)).optional().map_err(db_error)?.flatten();
            let duration = started.map(|value| ended_at_ms.saturating_sub(value));
            let updated = connection.execute("UPDATE sessions SET ended_at_ms = ?2, listening_duration_ms = ?3, outcome = ?4, exit_code = ?5, observation_count = (SELECT COUNT(*) FROM observations WHERE session_id = ?1) WHERE run_id = ?1", params![run_id, ended_at_ms, duration, outcome, exit_code]).map_err(db_error)?;
            if updated != 1 {
                return Err(format!("journal session {run_id} was not found during finalization"));
            }
            for diagnostic in diagnostic_tail {
                connection.execute("INSERT INTO session_diagnostics (session_id, source, message, recorded_at_ms) SELECT ?1, 'terminal', ?2, ?3 WHERE (SELECT COUNT(*) FROM session_diagnostics WHERE session_id = ?1) < ?4", params![run_id, truncate(diagnostic, MAX_DIAGNOSTIC_BYTES), ended_at_ms, MAX_DIAGNOSTICS as i64]).map_err(db_error)?;
            }
            Ok(())
        })
    }

    pub fn list_sessions(&self) -> Result<Vec<JournalSession>, String> {
        self.with_connection(|connection| {
            let mut statement = connection.prepare("SELECT run_id, source_kind, created_at_ms, started_at_ms, ended_at_ms, decoder_name, decoder_version, configured_frequency_hz, max_duration_seconds, listening_duration_ms, receiver_snapshot_json, outcome, exit_code, observation_count FROM sessions ORDER BY created_at_ms DESC").map_err(db_error)?;
            let rows = statement.query_map([], session_from_row).map_err(db_error)?;
            rows.map(|row| row.map_err(db_error).and_then(|session| self.attach_diagnostics(connection, session))).collect()
        })
    }

    pub fn get_session(&self, run_id: &str) -> Result<Option<JournalSessionDetail>, String> {
        self.with_connection(|connection| {
            let session = connection.query_row("SELECT run_id, source_kind, created_at_ms, started_at_ms, ended_at_ms, decoder_name, decoder_version, configured_frequency_hz, max_duration_seconds, listening_duration_ms, receiver_snapshot_json, outcome, exit_code, observation_count FROM sessions WHERE run_id = ?1", params![run_id], session_from_row).optional().map_err(db_error)?;
            let Some(session) = session else { return Ok(None); };
            let session = self.attach_diagnostics(connection, session)?;
            let mut statement = connection.prepare("SELECT observation_id, session_id, line_number, raw_json, fields_json, source_kind, receipt_timestamp_ms, decoder_timestamp_json, model, protocol_json, configured_frequency_hz, reported_frequency_json, reported_rssi_json, reported_snr_json FROM observations WHERE session_id = ?1 ORDER BY line_number").map_err(db_error)?;
            let observations = statement.query_map(params![run_id], observation_from_row).map_err(db_error)?.map(|row| row.map_err(db_error)).collect::<Result<Vec<_>, _>>()?;
            Ok(Some(JournalSessionDetail { session, observations }))
        })
    }

    pub fn list_discoveries(&self) -> Result<Vec<Discovery>, String> {
        self.with_connection(|connection| {
            let mut statement = connection.prepare("SELECT discovery_id, title, note, evidence_label, created_at_ms, updated_at_ms, (SELECT COUNT(*) FROM discovery_observation_links link WHERE link.discovery_id = discoveries.discovery_id) FROM discoveries ORDER BY created_at_ms DESC").map_err(db_error)?;
            statement.query_map([], discovery_from_row).map_err(db_error)?.map(|row| row.map_err(db_error)).collect()
        })
    }

    pub fn get_discovery(&self, discovery_id: &str) -> Result<Option<DiscoveryDetail>, String> {
        self.with_connection(|connection| {
            let discovery = connection.query_row("SELECT discovery_id, title, note, evidence_label, created_at_ms, updated_at_ms, (SELECT COUNT(*) FROM discovery_observation_links link WHERE link.discovery_id = discoveries.discovery_id) FROM discoveries WHERE discovery_id = ?1", params![discovery_id], discovery_from_row).optional().map_err(db_error)?;
            let Some(discovery) = discovery else { return Ok(None); };
            let mut statement = connection.prepare("SELECT observation_id, session_id, line_number, raw_json, fields_json, source_kind, receipt_timestamp_ms, decoder_timestamp_json, model, protocol_json, configured_frequency_hz, reported_frequency_json, reported_rssi_json, reported_snr_json FROM observations WHERE observation_id IN (SELECT observation_id FROM discovery_observation_links WHERE discovery_id = ?1) ORDER BY receipt_timestamp_ms, line_number").map_err(db_error)?;
            let observations = statement.query_map(params![discovery_id], observation_from_row).map_err(db_error)?.map(|row| row.map_err(db_error)).collect::<Result<Vec<_>, _>>()?;
            Ok(Some(DiscoveryDetail { discovery, observations }))
        })
    }

    pub fn create_discovery(
        &self,
        title: &str,
        note: Option<&str>,
        evidence_label: &str,
        observation_ids: &[String],
        created_at_ms: i64,
    ) -> Result<String, String> {
        validate_discovery_input(title, note, evidence_label, observation_ids)?;
        let discovery_id = format!("discovery-{created_at_ms}-{}", unique_suffix());
        self.with_connection(|connection| {
            let transaction = connection.unchecked_transaction().map_err(db_error)?;
            for observation_id in observation_ids {
                let valid: Option<String> = transaction.query_row("SELECT observation_id FROM observations WHERE observation_id = ?1 AND source_kind = 'rtl_433_live'", params![observation_id], |row| row.get(0)).optional().map_err(db_error)?;
                if valid.is_none() { return Err(format!("saved real observation {observation_id} was not found")); }
            }
            transaction.execute("INSERT INTO discoveries (discovery_id, title, note, evidence_label, created_at_ms, updated_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?5)", params![discovery_id, title.trim(), note.map(str::trim).filter(|value| !value.is_empty()), evidence_label, created_at_ms]).map_err(db_error)?;
            for observation_id in observation_ids {
                transaction.execute("INSERT INTO discovery_observation_links (discovery_id, observation_id, evidence_label) VALUES (?1, ?2, ?3)", params![discovery_id, observation_id, evidence_label]).map_err(db_error)?;
            }
            transaction.commit().map_err(db_error)?;
            Ok(discovery_id)
        })
    }

    pub fn update_discovery(
        &self,
        discovery_id: &str,
        title: &str,
        note: Option<&str>,
        evidence_label: &str,
        updated_at_ms: i64,
    ) -> Result<(), String> {
        validate_discovery_input(title, note, evidence_label, &[String::from("placeholder")])?;
        self.with_connection(|connection| {
            let updated = connection.execute("UPDATE discoveries SET title = ?2, note = ?3, evidence_label = ?4, updated_at_ms = ?5 WHERE discovery_id = ?1", params![discovery_id, title.trim(), note.map(str::trim).filter(|value| !value.is_empty()), evidence_label, updated_at_ms]).map_err(db_error)?;
            if updated != 1 { return Err(format!("discovery {discovery_id} was not found")); }
            connection.execute("UPDATE discovery_observation_links SET evidence_label = ?2 WHERE discovery_id = ?1", params![discovery_id, evidence_label]).map_err(db_error)?;
            Ok(())
        })
    }

    pub fn link_observations(
        &self,
        discovery_id: &str,
        observation_ids: &[String],
        updated_at_ms: i64,
    ) -> Result<(), String> {
        if observation_ids.is_empty() {
            return Err("select at least one saved real observation".into());
        }
        self.with_connection(|connection| {
            let transaction = connection.unchecked_transaction().map_err(db_error)?;
            let exists: Option<String> = transaction.query_row("SELECT discovery_id FROM discoveries WHERE discovery_id = ?1", params![discovery_id], |row| row.get(0)).optional().map_err(db_error)?;
            if exists.is_none() { return Err(format!("discovery {discovery_id} was not found")); }
            for observation_id in observation_ids {
                let valid: Option<String> = transaction.query_row("SELECT observation_id FROM observations WHERE observation_id = ?1 AND source_kind = 'rtl_433_live'", params![observation_id], |row| row.get(0)).optional().map_err(db_error)?;
                if valid.is_none() { return Err(format!("saved real observation {observation_id} was not found")); }
                transaction.execute("INSERT OR IGNORE INTO discovery_observation_links (discovery_id, observation_id, evidence_label) SELECT ?1, ?2, evidence_label FROM discoveries WHERE discovery_id = ?1", params![discovery_id, observation_id]).map_err(db_error)?;
            }
            transaction.execute("UPDATE discoveries SET updated_at_ms = ?2 WHERE discovery_id = ?1", params![discovery_id, updated_at_ms]).map_err(db_error)?;
            transaction.commit().map_err(db_error)
        })
    }

    fn attach_diagnostics(
        &self,
        connection: &Connection,
        mut session: JournalSession,
    ) -> Result<JournalSession, String> {
        let mut statement = connection.prepare("SELECT source, message, recorded_at_ms FROM session_diagnostics WHERE session_id = ?1 ORDER BY diagnostic_id").map_err(db_error)?;
        session.diagnostics = statement
            .query_map(params![session.run_id], |row| {
                Ok(JournalDiagnostic {
                    source: row.get(0)?,
                    message: row.get(1)?,
                    recorded_at_ms: row.get(2)?,
                })
            })
            .map_err(db_error)?
            .map(|row| row.map_err(db_error))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(session)
    }
}

#[tauri::command]
pub async fn list_journal_sessions(
    state: State<'_, JournalStore>,
) -> Result<Vec<JournalSession>, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.list_sessions())
        .await
        .map_err(|error| format!("journal read worker failed: {error}"))?
}

#[tauri::command]
pub async fn get_journal_session(
    state: State<'_, JournalStore>,
    run_id: String,
) -> Result<Option<JournalSessionDetail>, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.get_session(&run_id))
        .await
        .map_err(|error| format!("journal read worker failed: {error}"))?
}

#[tauri::command]
pub async fn list_discoveries(state: State<'_, JournalStore>) -> Result<Vec<Discovery>, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.list_discoveries())
        .await
        .map_err(|error| format!("journal read worker failed: {error}"))?
}

#[tauri::command]
pub async fn get_discovery(
    state: State<'_, JournalStore>,
    discovery_id: String,
) -> Result<Option<DiscoveryDetail>, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.get_discovery(&discovery_id))
        .await
        .map_err(|error| format!("journal read worker failed: {error}"))?
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDiscoveryRequest {
    pub title: String,
    pub note: Option<String>,
    pub evidence_label: String,
    pub observation_ids: Vec<String>,
}

#[tauri::command]
pub async fn create_discovery(
    state: State<'_, JournalStore>,
    request: CreateDiscoveryRequest,
) -> Result<String, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.create_discovery(
            &request.title,
            request.note.as_deref(),
            &request.evidence_label,
            &request.observation_ids,
            now_ms(),
        )
    })
    .await
    .map_err(|error| format!("journal write worker failed: {error}"))?
}

#[tauri::command]
pub async fn update_discovery(
    state: State<'_, JournalStore>,
    discovery_id: String,
    request: CreateDiscoveryRequest,
) -> Result<(), String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.update_discovery(
            &discovery_id,
            &request.title,
            request.note.as_deref(),
            &request.evidence_label,
            now_ms(),
        )
    })
    .await
    .map_err(|error| format!("journal write worker failed: {error}"))?
}

#[tauri::command]
pub async fn link_discovery_observations(
    state: State<'_, JournalStore>,
    discovery_id: String,
    observation_ids: Vec<String>,
) -> Result<(), String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.link_observations(&discovery_id, &observation_ids, now_ms())
    })
    .await
    .map_err(|error| format!("journal write worker failed: {error}"))?
}

fn migrate(connection: &Connection) -> Result<(), String> {
    let version: i32 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(db_error)?;
    if version > SCHEMA_VERSION {
        return Err(format!(
            "journal schema version {version} is newer than supported version {SCHEMA_VERSION}"
        ));
    }
    if version == 0 {
        let transaction = connection.unchecked_transaction().map_err(db_error)?;
        transaction.execute_batch("CREATE TABLE sessions (run_id TEXT PRIMARY KEY, source_kind TEXT NOT NULL CHECK (source_kind = 'rtl_433_live'), created_at_ms INTEGER NOT NULL, started_at_ms INTEGER, ended_at_ms INTEGER, decoder_name TEXT NOT NULL, decoder_version TEXT, configured_frequency_hz INTEGER NOT NULL, max_duration_seconds INTEGER NOT NULL, listening_duration_ms INTEGER, receiver_snapshot_json TEXT NOT NULL, outcome TEXT CHECK (outcome IS NULL OR outcome IN ('ended','stopped','timeout','failed','cleanup_uncertain','interrupted')), exit_code INTEGER, observation_count INTEGER NOT NULL DEFAULT 0); CREATE TABLE observations (observation_id TEXT PRIMARY KEY, session_id TEXT NOT NULL REFERENCES sessions(run_id) ON DELETE CASCADE, line_number INTEGER NOT NULL, raw_json TEXT NOT NULL, fields_json TEXT NOT NULL, source_kind TEXT NOT NULL CHECK (source_kind = 'rtl_433_live'), receipt_timestamp_ms INTEGER NOT NULL, decoder_timestamp_json TEXT, model TEXT, protocol_json TEXT, configured_frequency_hz INTEGER NOT NULL, reported_frequency_json TEXT, reported_rssi_json TEXT, reported_snr_json TEXT, UNIQUE(session_id, line_number)); CREATE TABLE session_diagnostics (diagnostic_id INTEGER PRIMARY KEY AUTOINCREMENT, session_id TEXT NOT NULL REFERENCES sessions(run_id) ON DELETE CASCADE, source TEXT NOT NULL, message TEXT NOT NULL, recorded_at_ms INTEGER NOT NULL); CREATE INDEX sessions_recent ON sessions(created_at_ms DESC); CREATE INDEX observations_session ON observations(session_id, line_number); CREATE INDEX diagnostics_session ON session_diagnostics(session_id, diagnostic_id); PRAGMA user_version = 1;").map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
    }
    if version < 2 {
        let transaction = connection.unchecked_transaction().map_err(db_error)?;
        transaction.execute_batch("CREATE TABLE discoveries (discovery_id TEXT PRIMARY KEY, title TEXT NOT NULL CHECK (length(trim(title)) BETWEEN 1 AND 120), note TEXT, evidence_label TEXT NOT NULL CHECK (evidence_label IN ('unidentified','candidate','user_labeled')), created_at_ms INTEGER NOT NULL, updated_at_ms INTEGER NOT NULL); CREATE TABLE discovery_observation_links (discovery_id TEXT NOT NULL REFERENCES discoveries(discovery_id) ON DELETE CASCADE, observation_id TEXT NOT NULL REFERENCES observations(observation_id) ON DELETE CASCADE, evidence_label TEXT NOT NULL CHECK (evidence_label IN ('unidentified','candidate','user_labeled')), PRIMARY KEY (discovery_id, observation_id)); CREATE INDEX discoveries_recent ON discoveries(updated_at_ms DESC); CREATE INDEX discovery_links_observation ON discovery_observation_links(observation_id); PRAGMA user_version = 2;").map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
    }
    Ok(())
}

fn recover_incomplete(connection: &Connection) -> Result<(), String> {
    connection.execute("UPDATE sessions SET outcome = 'interrupted', ended_at_ms = COALESCE(ended_at_ms, CAST(strftime('%s','now') AS INTEGER) * 1000), listening_duration_ms = CASE WHEN started_at_ms IS NULL THEN NULL ELSE (COALESCE(ended_at_ms, CAST(strftime('%s','now') AS INTEGER) * 1000) - started_at_ms) END WHERE outcome IS NULL", []).map(|_| ()).map_err(db_error)
}

fn session_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<JournalSession> {
    let receiver_json: String = row.get(10)?;
    Ok(JournalSession {
        run_id: row.get(0)?,
        source_kind: row.get(1)?,
        created_at_ms: row.get(2)?,
        started_at_ms: row.get(3)?,
        ended_at_ms: row.get(4)?,
        decoder_name: row.get(5)?,
        decoder_version: row.get(6)?,
        configured_frequency_hz: row.get(7)?,
        max_duration_seconds: row.get(8)?,
        listening_duration_ms: row.get(9)?,
        receiver_snapshot: serde_json::from_str(&receiver_json).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                10,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
        outcome: row.get(11)?,
        exit_code: row.get(12)?,
        observation_count: row.get(13)?,
        diagnostics: Vec::new(),
    })
}

fn observation_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<JournalObservation> {
    Ok(JournalObservation {
        observation_id: row.get(0)?,
        session_id: row.get(1)?,
        line_number: row.get(2)?,
        raw_json: row.get(3)?,
        fields: parse_json_column(row.get(4)?, 4)?,
        source_kind: row.get(5)?,
        receipt_timestamp_ms: row.get(6)?,
        decoder_timestamp: optional_json(row.get(7)?, 7)?,
        model: row.get(8)?,
        protocol: optional_json(row.get(9)?, 9)?,
        configured_frequency_hz: row.get(10)?,
        reported_frequency: optional_json(row.get(11)?, 11)?,
        reported_rssi: optional_json(row.get(12)?, 12)?,
        reported_snr: optional_json(row.get(13)?, 13)?,
    })
}

fn parse_json_column(value: String, index: usize) -> rusqlite::Result<serde_json::Value> {
    serde_json::from_str(&value).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })
}
fn optional_json(
    value: Option<String>,
    index: usize,
) -> rusqlite::Result<Option<serde_json::Value>> {
    value
        .map(|value| parse_json_column(value, index))
        .transpose()
}
fn json_text(value: &Option<serde_json::Value>) -> Result<Option<String>, String> {
    value
        .as_ref()
        .map(serde_json::to_string)
        .transpose()
        .map_err(|error| format!("could not encode JSON field: {error}"))
}
fn truncate(value: &str, max_bytes: usize) -> String {
    if value.len() <= max_bytes {
        value.to_owned()
    } else {
        value
            .char_indices()
            .take_while(|(index, _)| *index < max_bytes)
            .map(|(_, character)| character)
            .collect()
    }
}
fn db_error(error: rusqlite::Error) -> String {
    format!("journal database error: {error}")
}

fn validate_discovery_input(
    title: &str,
    note: Option<&str>,
    evidence_label: &str,
    observation_ids: &[String],
) -> Result<(), String> {
    let title = title.trim();
    if title.is_empty() || title.len() > 120 {
        return Err("discovery name must be between 1 and 120 characters".into());
    }
    if note.map(str::len).unwrap_or(0) > 4000 {
        return Err("field notes must be at most 4000 characters".into());
    }
    if !matches!(
        evidence_label,
        "unidentified" | "candidate" | "user_labeled"
    ) {
        return Err("evidence label must be unidentified, candidate, or user_labeled".into());
    }
    if observation_ids.is_empty() {
        return Err("select at least one saved real observation".into());
    }
    Ok(())
}

fn unique_suffix() -> u32 {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn discovery_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Discovery> {
    Ok(Discovery {
        discovery_id: row.get(0)?,
        title: row.get(1)?,
        note: row.get(2)?,
        evidence_label: row.get(3)?,
        created_at_ms: row.get(4)?,
        updated_at_ms: row.get(5)?,
        observation_count: row.get(6)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live_rtl433::parse_json_line;
    use crate::receiver_discovery::{
        IdentityQuality, ReceiverIdentity, SelectionField, UsbDescriptor,
    };
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "rf-pokedex-{label}-{}-{}.sqlite",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }
    fn receiver() -> ReceiverDescriptor {
        ReceiverDescriptor {
            index: 0,
            name: Some("fake receiver".into()),
            usb: UsbDescriptor {
                manufacturer: Some("test".into()),
                product: Some("fake".into()),
                serial: Some("TEST-0001".into()),
                read_error: None,
            },
            identity: ReceiverIdentity {
                quality: IdentityQuality::UniqueSerial,
                selection_field: SelectionField::UsbSerial,
                selection_value: Some("TEST-0001".into()),
                warning: None,
            },
        }
    }

    #[test]
    fn migration_is_idempotent_and_reopen_preserves_zero_session() {
        let path = temp_path("migration");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        store.create_session("run-zero", &receiver(), 10).unwrap();
        store
            .finish_session("run-zero", "ended", Some(0), 20, &[])
            .unwrap();
        drop(store);
        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        let sessions = reopened.list_sessions().unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].observation_count, 0);
        assert_eq!(sessions[0].outcome.as_deref(), Some("ended"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn raw_unknown_json_and_duplicate_delivery_survive_reopen() {
        let path = temp_path("observation");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        store.create_session("run-json", &receiver(), 10).unwrap();
        let observation =
            parse_json_line("run-json", 1, r#"{"model":"x","unknown":{"value":true}}"#).unwrap();
        store.record_observation(&observation).unwrap();
        store.record_observation(&observation).unwrap();
        store
            .finish_session("run-json", "ended", Some(0), 20, &[])
            .unwrap();
        let detail = JournalStore::open_for_test(path.clone())
            .unwrap()
            .get_session("run-json")
            .unwrap()
            .unwrap();
        assert_eq!(detail.observations.len(), 1);
        assert_eq!(detail.observations[0].raw_json, observation.raw_json);
        assert_eq!(detail.observations[0].fields["unknown"]["value"], true);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn incomplete_sessions_recover_as_interrupted() {
        let path = temp_path("recovery");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        store.create_session("run-crash", &receiver(), 10).unwrap();
        drop(store);
        let session = JournalStore::open_for_test(path.clone())
            .unwrap()
            .list_sessions()
            .unwrap()
            .remove(0);
        assert_eq!(session.outcome.as_deref(), Some("interrupted"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn newer_schema_is_rejected_without_resetting_data() {
        let path = temp_path("newer-schema");
        let connection = Connection::open(&path).unwrap();
        connection.pragma_update(None, "user_version", 999).unwrap();
        drop(connection);
        let error = JournalStore::open_for_test(path.clone()).unwrap_err();
        assert!(error.contains("newer than supported"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn database_parent_failure_is_actionable() {
        let parent = temp_path("not-a-directory");
        fs::write(&parent, b"not a directory").unwrap();
        let error = JournalStore::open_for_test(parent.join("journal.sqlite3")).unwrap_err();
        assert!(error.contains("journal directory") || error.contains("journal database"));
        let _ = fs::remove_file(parent);
    }

    #[test]
    fn finalization_missing_session_is_not_reported_as_success() {
        let path = temp_path("missing-finalization");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let error = store
            .finish_session("missing", "stopped", None, 10, &[])
            .unwrap_err();
        assert!(error.contains("was not found"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn discovery_requires_saved_real_evidence_and_survives_reopen() {
        let path = temp_path("discoveries");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        store
            .create_session("run-discovery", &receiver(), 10)
            .unwrap();
        let first = parse_json_line(
            "run-discovery",
            1,
            r#"{"model":"meter","unknown_key":{"kept":true}}"#,
        )
        .unwrap();
        let second =
            parse_json_line("run-discovery", 2, r#"{"model":"meter","protocol":7}"#).unwrap();
        store.record_observation(&first).unwrap();
        store.record_observation(&second).unwrap();
        let ids = vec![format!("run-discovery:1"), format!("run-discovery:2")];
        let discovery_id = store
            .create_discovery(
                "Back porch meter",
                Some("Check again next expedition"),
                "candidate",
                &ids,
                30,
            )
            .unwrap();
        store.link_observations(&discovery_id, &ids, 31).unwrap();
        let detail = JournalStore::open_for_test(path.clone())
            .unwrap()
            .get_discovery(&discovery_id)
            .unwrap()
            .unwrap();
        assert_eq!(detail.discovery.title, "Back porch meter");
        assert_eq!(detail.observations.len(), 2);
        assert_eq!(detail.observations[0].fields["unknown_key"]["kept"], true);
        assert_eq!(detail.discovery.observation_count, 2);
        let invalid = store
            .create_discovery(
                "No evidence",
                None,
                "unidentified",
                &["missing:1".into()],
                40,
            )
            .unwrap_err();
        assert!(invalid.contains("was not found"));
        let duplicate = store.link_observations(&discovery_id, &ids, 41);
        assert!(duplicate.is_ok());
        assert_eq!(
            store
                .get_discovery(&discovery_id)
                .unwrap()
                .unwrap()
                .observations
                .len(),
            2
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn v1_schema_migrates_without_losing_observations() {
        let path = temp_path("v1-upgrade");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        store.create_session("run-v1", &receiver(), 10).unwrap();
        let observation = parse_json_line("run-v1", 1, r#"{"model":"legacy"}"#).unwrap();
        store.record_observation(&observation).unwrap();
        drop(store);
        let connection = Connection::open(&path).unwrap();
        connection
            .execute("DROP TABLE discovery_observation_links", [])
            .ok();
        connection.execute("DROP TABLE discoveries", []).ok();
        connection.pragma_update(None, "user_version", 1).unwrap();
        drop(connection);
        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        assert_eq!(
            reopened
                .get_session("run-v1")
                .unwrap()
                .unwrap()
                .observations
                .len(),
            1
        );
        assert!(reopened.list_discoveries().unwrap().is_empty());
        let _ = fs::remove_file(path);
    }
}
