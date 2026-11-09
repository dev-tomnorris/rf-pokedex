use crate::discovery::{SurveyCandidate, SurveyPlan, SurveyWindow};
use crate::live_rtl433::{
    ExplorationPlan, ExplorationProfileRequest, LiveObservation, MAX_DURATION_SECONDS,
};
use crate::receiver_discovery::ReceiverDescriptor;
use crate::spectrum_lab::{FeatureAnalysis, LabCapture};
use crate::satdump::SatDumpFile;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tauri::State;

pub(crate) const SCHEMA_VERSION: i32 = 19;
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
    pub profile_id: String,
    pub profile_version: i64,
    pub configured_frequencies_hz: Vec<i64>,
    pub hopping: bool,
    pub dwell_seconds: Option<i64>,
    pub sample_rate_hz: Option<i64>,
    pub coverage_kind: String,
    pub coverage_note: String,
    pub requested_profile: serde_json::Value,
    pub effective_plan: ExplorationPlan,
    pub max_duration_seconds: i64,
    pub listening_duration_ms: Option<i64>,
    pub receiver_snapshot: ReceiverDescriptor,
    pub outcome: Option<String>,
    pub exit_code: Option<i32>,
    pub observation_count: i64,
    pub diagnostics: Vec<JournalDiagnostic>,
    pub capture_id: Option<String>,
    pub survey_start_frequency_hz: Option<u64>,
    pub survey_end_frequency_hz: Option<u64>,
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
    pub configured_frequency_hz: Option<i64>,
    pub reported_frequency: Option<serde_json::Value>,
    pub reported_rssi: Option<serde_json::Value>,
    pub reported_snr: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalSessionDetail {
    pub session: JournalSession,
    pub observations: Vec<JournalObservation>,
    pub survey_windows: Vec<SurveyWindow>,
    pub survey_candidates: Vec<SurveyCandidate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SatDumpImport {
    pub import_id: String,
    pub source_path: String,
    pub source_kind: String,
    pub imported_at_ms: i64,
    pub total_files: usize,
    pub supported_files: usize,
    pub decoded_product_count: usize,
    pub image_product_count: usize,
    pub unknowns: Vec<String>,
    pub files: Vec<SatDumpFile>,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Investigation {
    pub investigation_id: String,
    pub title: String,
    pub description: Option<String>,
    pub frequency_hz: Option<i64>,
    pub range_start_hz: Option<i64>,
    pub range_end_hz: Option<i64>,
    pub identity_status: String,
    pub archived: bool,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub entry_count: i64,
    pub evidence_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResearchEntry {
    pub entry_id: String,
    pub investigation_id: String,
    pub entry_type: String,
    pub body: String,
    pub hypothesis_status: Option<String>,
    pub created_at_ms: i64,
    pub edited_at_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceReference {
    pub source_type: String,
    pub source_id: String,
    pub title: String,
    pub recorded_at_ms: Option<i64>,
    pub frequency_hz: Option<f64>,
    pub range_start_hz: Option<i64>,
    pub range_end_hz: Option<i64>,
    pub summary: String,
    pub quality: String,
    pub available: bool,
    pub journal_run_id: Option<String>,
    pub survey_run_id: Option<String>,
    pub session_outcome: Option<String>,
    pub survey_passes: Option<usize>,
    pub survey_completed_windows: Option<usize>,
    pub survey_candidate_count: Option<usize>,
    pub observed_pass_count: Option<usize>,
    pub prominence_db: Option<f64>,
    pub capture_datatype: Option<String>,
    pub capture_sample_rate_hz: Option<f64>,
    pub capture_duration_seconds: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldGuideCard {
    pub rule_id: String,
    pub title: String,
    pub measured: String,
    pub may_suggest: String,
    pub unknown: String,
    pub next_experiment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResearchSummaryCitation {
    pub source_type: String,
    pub source_id: String,
    pub source_title: String,
    pub available: bool,
    pub field: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResearchSummaryValue {
    pub field: String,
    pub value: String,
    pub unit: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResearchSummaryItem {
    pub item_id: String,
    pub title: String,
    pub statement: String,
    pub citations: Vec<ResearchSummaryCitation>,
    pub fields: Vec<String>,
    pub values: Vec<ResearchSummaryValue>,
    pub rule_id: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResearchSummaryConflict {
    pub conflict_id: String,
    pub field: String,
    pub statement: String,
    pub citations: Vec<ResearchSummaryCitation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResearchSummaryRecommendation {
    pub recommendation_id: String,
    pub title: String,
    pub question: String,
    pub statement: String,
    pub destination: String,
    pub citations: Vec<ResearchSummaryCitation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResearchSummary {
    pub summary_version: String,
    pub measured_facts: Vec<ResearchSummaryItem>,
    pub interpretations: Vec<ResearchSummaryItem>,
    pub unknowns: Vec<ResearchSummaryItem>,
    pub conflicts: Vec<ResearchSummaryConflict>,
    pub recommendations: Vec<ResearchSummaryRecommendation>,
    pub available_evidence_count: usize,
    pub unavailable_evidence_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExperimentEvidence {
    pub role: String,
    pub source_type: String,
    pub source_id: String,
    pub available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExperimentHistory {
    pub history_id: i64,
    pub event_type: String,
    pub from_status: Option<String>,
    pub to_status: Option<String>,
    pub note: Option<String>,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExperimentOutcome {
    pub outcome_id: String,
    pub summary: String,
    pub evidence_state: String,
    pub recorded_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResearchExperiment {
    pub experiment_id: String,
    pub investigation_id: String,
    pub template_id: Option<String>,
    pub template_version: Option<i64>,
    pub question: String,
    pub purpose: String,
    pub method: String,
    pub expected_observations: String,
    pub limitations: String,
    pub notes: String,
    pub planned_settings: serde_json::Value,
    pub status: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub started_at_ms: Option<i64>,
    pub ended_at_ms: Option<i64>,
    pub evidence: Vec<ExperimentEvidence>,
    pub history: Vec<ExperimentHistory>,
    pub outcome: Option<ExperimentOutcome>,
    pub comparisons: Vec<ExperimentComparison>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonValue {
    pub property: String,
    pub label: String,
    pub baseline: String,
    pub follow_up: String,
    pub difference: Option<f64>,
    pub unit: Option<String>,
    pub interpretation: String,
    pub comparable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExperimentComparison {
    pub comparison_id: String,
    pub experiment_id: String,
    pub baseline: ExperimentEvidence,
    pub follow_up: ExperimentEvidence,
    pub assessment: String,
    pub values: Vec<ComparisonValue>,
    pub limitations: Vec<String>,
    pub recommendations: Vec<String>,
    pub algorithm_version: String,
    pub created_at_ms: i64,
    pub learning: Option<ExperimentLearning>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExperimentLearning {
    pub learning_id: String,
    pub question: String,
    pub interpretation: String,
    pub hypothesis_status: String,
    pub next_investigation: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvestigationDetail {
    pub investigation: Investigation,
    pub entries: Vec<ResearchEntry>,
    pub evidence: Vec<EvidenceReference>,
    pub field_guide_version: String,
    pub field_guide: Vec<FieldGuideCard>,
    pub research_summary: ResearchSummary,
    pub experiments: Vec<ResearchExperiment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionSpecimen {
    pub specimen_id: String,
    pub name: String,
    pub identity_status: String,
    pub notes: Option<String>,
    pub classification: Option<String>,
    pub investigation_id: Option<String>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub evidence_count: i64,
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
        store.reconcile_unlinked_live_captures()?;
        Ok(store)
    }

    #[cfg(test)]
    pub fn open_for_test(path: PathBuf) -> Result<Self, String> {
        Self::open(path)
    }

    pub(crate) fn with_connection<T>(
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
        let plan = ExplorationPlan {
            engine: "rtl_433".into(),
            profile_id: "wireless_433_fixed".into(),
            profile_version: 1,
            frequencies_hz: vec![433_920_000],
            hopping: false,
            dwell_seconds: None,
            duration_seconds: MAX_DURATION_SECONDS,
            sample_rate_hz: None,
            coverage_kind: "fixed".into(),
            coverage_note: "One configured frequency is selected for the bounded run; decoder liveness does not establish RF reception.".into(),
            mode: None,
            demodulator: None,
            audio_backend: None,
            audio_format: None,
            audio_rate_hz: None,
            provenance_note: None,
            gain: None,
            command_args: None,
        };
        self.create_session_with_plan(run_id, receiver, created_at_ms, &plan)
    }

    pub fn create_session_with_plan(
        &self,
        run_id: &str,
        receiver: &ReceiverDescriptor,
        created_at_ms: i64,
        plan: &ExplorationPlan,
    ) -> Result<(), String> {
        let requested_profile = serde_json::to_string(&ExplorationProfileRequest {
            profile_id: plan.profile_id.clone(),
            duration_seconds: Some(plan.duration_seconds),
            dwell_seconds: plan.dwell_seconds,
            sample_rate_hz: plan.sample_rate_hz,
        })
        .map_err(|error| format!("could not encode requested profile: {error}"))?;
        self.create_session_with_metadata(
            run_id,
            "rtl_433_live",
            "rtl_433",
            receiver,
            created_at_ms,
            plan.frequencies_hz[0],
            plan.duration_seconds,
            &serde_json::from_str(&requested_profile)
                .map_err(|error| format!("could not decode requested profile: {error}"))?,
            &serde_json::to_value(plan)
                .map_err(|error| format!("could not encode effective plan: {error}"))?,
        )
    }

    pub fn create_session_with_metadata(
        &self,
        run_id: &str,
        source_kind: &str,
        decoder_name: &str,
        receiver: &ReceiverDescriptor,
        created_at_ms: i64,
        configured_frequency_hz: u64,
        max_duration_seconds: u64,
        requested_profile: &serde_json::Value,
        effective_plan: &serde_json::Value,
    ) -> Result<(), String> {
        if !matches!(
            source_kind,
            "rtl_433_live" | "weather_radio_live" | "iq_capture_live" | "rf_survey_live"
        ) {
            return Err(format!("unsupported journal source kind: {source_kind}"));
        }
        let receiver_json = serde_json::to_string(receiver)
            .map_err(|error| format!("could not encode receiver snapshot: {error}"))?;
        let plan: ExplorationPlan = serde_json::from_value(effective_plan.clone())
            .map_err(|error| format!("could not decode effective plan: {error}"))?;
        let requested_profile = serde_json::to_string(requested_profile)
            .map_err(|error| format!("could not encode requested profile: {error}"))?;
        let effective_plan = serde_json::to_string(effective_plan)
            .map_err(|error| format!("could not encode effective plan: {error}"))?;
        let frequencies_json = serde_json::to_string(&plan.frequencies_hz)
            .map_err(|error| format!("could not encode configured frequencies: {error}"))?;
        self.with_connection(|connection| connection.execute(
            "INSERT INTO sessions (run_id, source_kind, created_at_ms, decoder_name, configured_frequency_hz, max_duration_seconds, receiver_snapshot_json, profile_id, profile_version, configured_frequencies_json, hopping, dwell_seconds, sample_rate_hz, coverage_kind, coverage_note, requested_profile_json, effective_plan_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
            params![run_id, source_kind, created_at_ms, decoder_name, configured_frequency_hz as i64, max_duration_seconds as i64, receiver_json, plan.profile_id, plan.profile_version as i64, frequencies_json, plan.hopping as i64, plan.dwell_seconds.map(|value| value as i64), plan.sample_rate_hz.map(|value| value as i64), plan.coverage_kind, plan.coverage_note, requested_profile, effective_plan],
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
        self.with_connection(|connection| {
            let updated = connection
                .execute(
                    "UPDATE sessions SET started_at_ms = ?2, decoder_version = ?3, receiver_snapshot_json = ?4 WHERE run_id = ?1 AND outcome IS NULL",
                    params![run_id, started_at_ms, decoder_version, receiver_json],
                )
                .map_err(db_error)?;
            if updated != 1 {
                return Err(format!("journal session {run_id} was not pending when acquisition started"));
            }
            Ok(())
        })
    }

    pub fn update_effective_plan(&self, run_id: &str, plan: &serde_json::Value) -> Result<(), String> {
        let encoded = serde_json::to_string(plan).map_err(|error| format!("could not encode effective plan: {error}"))?;
        self.with_connection(|connection| connection.execute("UPDATE sessions SET effective_plan_json = ?2 WHERE run_id = ?1", params![run_id, encoded]).map(|_| ()).map_err(db_error))
    }

    pub fn set_capture_id(&self, run_id: &str, capture_id: &str) -> Result<(), String> {
        self.with_connection(|connection| {
            let updated = connection.execute(
                "UPDATE sessions SET capture_id = ?2 WHERE run_id = ?1 AND source_kind = 'iq_capture_live' AND outcome IN ('ended','stopped')",
                params![run_id, capture_id],
            ).map_err(db_error)?;
            if updated != 1 {
                return Err("I/Q Journal session was not eligible for capture linking".into());
            }
            Ok(())
        })
    }

    pub fn finalize_iq_capture(
        &self,
        run_id: &str,
        capture_id: &str,
        ended_at_ms: i64,
        exit_code: Option<i32>,
        diagnostics: &[String],
    ) -> Result<(), String> {
        self.with_connection(|connection| {
            let transaction = connection.unchecked_transaction().map_err(db_error)?;
            let capture_exists: Option<String> = transaction
                .query_row(
                    "SELECT capture_id FROM lab_captures WHERE capture_id = ?1 AND integrity = 'verified_at_import'",
                    params![capture_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(db_error)?;
            if capture_exists.is_none() {
                return Err("verified Laboratory capture was not found during Journal finalization".into());
            }
            let started: Option<i64> = transaction
                .query_row(
                    "SELECT started_at_ms FROM sessions WHERE run_id = ?1 AND source_kind = 'iq_capture_live' AND outcome IS NULL",
                    params![run_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(db_error)?
                .flatten();
            let duration = started.map(|value| ended_at_ms.saturating_sub(value));
            let updated = transaction
                .execute(
                    "UPDATE sessions SET ended_at_ms = ?2, listening_duration_ms = ?3, outcome = 'ended', exit_code = ?4, capture_id = ?5 WHERE run_id = ?1 AND source_kind = 'iq_capture_live' AND outcome IS NULL",
                    params![run_id, ended_at_ms, duration, exit_code, capture_id],
                )
                .map_err(db_error)?;
            if updated != 1 {
                return Err("I/Q Journal session was not pending during finalization".into());
            }
            for diagnostic in diagnostics {
                transaction
                    .execute(
                        "INSERT INTO session_diagnostics (session_id, source, message, recorded_at_ms) SELECT ?1, 'terminal', ?2, ?3 WHERE (SELECT COUNT(*) FROM session_diagnostics WHERE session_id = ?1) < ?4",
                        params![run_id, truncate(diagnostic, MAX_DIAGNOSTIC_BYTES), ended_at_ms, MAX_DIAGNOSTICS as i64],
                    )
                    .map_err(db_error)?;
            }
            transaction.commit().map_err(db_error)
        })
    }

    pub fn record_observation(&self, observation: &LiveObservation) -> Result<(), String> {
        let fields = serde_json::to_string(&observation.fields)
            .map_err(|error| format!("could not encode observation fields: {error}"))?;
        let observation_id = format!("{}:{}", observation.run_id, observation.line_number);
        self.with_connection(|connection| connection.execute(
            "INSERT OR IGNORE INTO observations (observation_id, session_id, line_number, raw_json, fields_json, source_kind, receipt_timestamp_ms, decoder_timestamp_json, model, protocol_json, configured_frequency_hz, reported_frequency_json, reported_rssi_json, reported_snr_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![observation_id, observation.run_id, observation.line_number as i64, observation.raw_json, fields, observation.source_kind, observation.receipt_timestamp_ms as i64, json_text(&observation.decoder_timestamp)?, observation.model, json_text(&observation.protocol)?, observation.configured_frequency_hz.map(|value| value as i64), json_text(&observation.reported_frequency)?, json_text(&observation.reported_rssi)?, json_text(&observation.reported_snr)?],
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

    pub fn create_survey_session(
        &self,
        run_id: &str,
        receiver: &ReceiverDescriptor,
        plan: &SurveyPlan,
        requested: &serde_json::Value,
        created_at_ms: i64,
    ) -> Result<(), String> {
        self.create_session_with_metadata(
            run_id,
            "rf_survey_live",
            "rtl_sdr",
            receiver,
            created_at_ms,
            plan.start_frequency_hz,
            plan.estimated_total_seconds,
            requested,
            &serde_json::json!({
                "engine": plan.engine.clone(),
                "profileId": plan.profile_id.clone(),
                "profileVersion": plan.profile_version,
                "startFrequencyHz": plan.start_frequency_hz,
                "endFrequencyHz": plan.end_frequency_hz,
                "frequenciesHz": plan.center_frequencies_hz.clone(),
                "hopping": true,
                "dwellSeconds": plan.dwell_seconds,
                "durationSeconds": plan.estimated_total_seconds,
                "sampleRateHz": plan.sample_rate_hz,
                "coverageKind": "sequential_survey",
                "coverageNote": plan.coverage_note.clone(),
                "mode": "spectrum_survey",
                "provenanceNote": format!("Detector {}", plan.detector_version)
                ,"passes": plan.passes,
                "estimatedTotalSeconds": plan.estimated_total_seconds,
                "groupingVersion": plan.grouping_version.clone(),
                "groupingParameters": plan.grouping_parameters.clone()
            }),
        )
    }

    pub fn insert_survey_window(&self, run_id: &str, window: &SurveyWindow) -> Result<(), String> {
        let diagnostic = window.diagnostic.as_deref();
        self.with_connection(|connection| connection.execute(
            "INSERT OR REPLACE INTO survey_windows (run_id, pass_index, window_index, center_frequency_hz, coverage_start_hz, coverage_end_hz, started_at_ms, ended_at_ms, dwell_seconds, sample_count, actual_bytes, status, diagnostic) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
            params![run_id, window.pass_index as i64, window.window_index as i64, window.center_frequency_hz as i64, window.coverage_start_hz as i64, window.coverage_end_hz as i64, window.started_at_ms, window.ended_at_ms, window.dwell_seconds as i64, window.sample_count as i64, window.actual_bytes as i64, window.status.clone(), diagnostic],
        ).map(|_| ()).map_err(db_error))
    }

    pub fn insert_survey_candidate(
        &self,
        run_id: &str,
        candidate: &SurveyCandidate,
    ) -> Result<(), String> {
        let windows =
            serde_json::to_string(&candidate.window_indices).map_err(|e| e.to_string())?;
        let limitations =
            serde_json::to_string(&candidate.limitations).map_err(|e| e.to_string())?;
        let measurements =
            serde_json::to_string(&candidate.measurements).map_err(|e| e.to_string())?;
        let observed_passes =
            serde_json::to_string(&candidate.observed_passes).map_err(|e| e.to_string())?;
        self.with_connection(|connection| connection.execute(
            "INSERT OR REPLACE INTO survey_candidates (candidate_id, run_id, center_frequency_hz, region_start_hz, region_end_hz, relative_level_db, prominence_db, bin_resolution_hz, window_indices_json, explanation, limitations_json, measurements_json, observed_passes_json) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
            params![candidate.candidate_id.clone(), run_id, candidate.center_frequency_hz as i64, candidate.region_start_hz as i64, candidate.region_end_hz as i64, candidate.relative_level_db, candidate.prominence_db, candidate.bin_resolution_hz, windows, candidate.explanation.clone(), limitations, measurements, observed_passes],
        ).map(|_| ()).map_err(db_error))
    }

    pub fn finish_survey_session(
        &self,
        run_id: &str,
        outcome: &str,
        ended_at_ms: i64,
        diagnostics: &[String],
    ) -> Result<(), String> {
        self.finish_session(run_id, outcome, None, ended_at_ms, diagnostics)
    }

    pub fn list_sessions(&self) -> Result<Vec<JournalSession>, String> {
        self.with_connection(|connection| {
            let mut statement = connection.prepare("SELECT run_id, source_kind, created_at_ms, started_at_ms, ended_at_ms, decoder_name, decoder_version, configured_frequency_hz, max_duration_seconds, listening_duration_ms, receiver_snapshot_json, outcome, exit_code, observation_count, profile_id, profile_version, configured_frequencies_json, hopping, dwell_seconds, sample_rate_hz, coverage_kind, coverage_note, requested_profile_json, effective_plan_json, capture_id FROM sessions ORDER BY created_at_ms DESC").map_err(db_error)?;
            let rows = statement.query_map([], session_from_row).map_err(db_error)?;
            rows.map(|row| row.map_err(db_error).and_then(|session| self.attach_diagnostics(connection, session))).collect()
        })
    }

    pub fn get_session(&self, run_id: &str) -> Result<Option<JournalSessionDetail>, String> {
        self.with_connection(|connection| {
            let session = connection.query_row("SELECT run_id, source_kind, created_at_ms, started_at_ms, ended_at_ms, decoder_name, decoder_version, configured_frequency_hz, max_duration_seconds, listening_duration_ms, receiver_snapshot_json, outcome, exit_code, observation_count, profile_id, profile_version, configured_frequencies_json, hopping, dwell_seconds, sample_rate_hz, coverage_kind, coverage_note, requested_profile_json, effective_plan_json, capture_id FROM sessions WHERE run_id = ?1", params![run_id], session_from_row).optional().map_err(db_error)?;
            let Some(session) = session else { return Ok(None); };
            let session = self.attach_diagnostics(connection, session)?;
            let mut statement = connection.prepare("SELECT observation_id, session_id, line_number, raw_json, fields_json, source_kind, receipt_timestamp_ms, decoder_timestamp_json, model, protocol_json, configured_frequency_hz, reported_frequency_json, reported_rssi_json, reported_snr_json FROM observations WHERE session_id = ?1 ORDER BY line_number").map_err(db_error)?;
            let observations = statement.query_map(params![run_id], observation_from_row).map_err(db_error)?.map(|row| row.map_err(db_error)).collect::<Result<Vec<_>, _>>()?;
            let mut windows = connection.prepare("SELECT pass_index, window_index, center_frequency_hz, coverage_start_hz, coverage_end_hz, started_at_ms, ended_at_ms, dwell_seconds, sample_count, actual_bytes, status, diagnostic FROM survey_windows WHERE run_id = ?1 ORDER BY pass_index, window_index").map_err(db_error)?;
            let survey_windows = windows.query_map(params![run_id], |row| Ok(SurveyWindow { pass_index: row.get::<_, i64>(0)? as usize, window_index: row.get::<_, i64>(1)? as usize, center_frequency_hz: row.get::<_, i64>(2)? as u64, coverage_start_hz: row.get::<_, i64>(3)? as u64, coverage_end_hz: row.get::<_, i64>(4)? as u64, started_at_ms: row.get(5)?, ended_at_ms: row.get(6)?, dwell_seconds: row.get::<_, i64>(7)? as u64, sample_count: row.get::<_, i64>(8)? as u64, actual_bytes: row.get::<_, i64>(9)? as u64, status: row.get(10)?, diagnostic: row.get(11)? })).map_err(db_error)?.map(|row| row.map_err(db_error)).collect::<Result<Vec<_>, _>>()?;
            let mut candidates = connection.prepare("SELECT candidate_id, center_frequency_hz, region_start_hz, region_end_hz, relative_level_db, prominence_db, bin_resolution_hz, window_indices_json, explanation, limitations_json, measurements_json, observed_passes_json FROM survey_candidates WHERE run_id = ?1 ORDER BY center_frequency_hz").map_err(db_error)?;
            let survey_start = session.survey_start_frequency_hz;
            let survey_end = session.survey_end_frequency_hz;
            let survey_candidates = candidates.query_map(params![run_id], |row| {
                let region_start_hz = row.get::<_, i64>(2)? as u64;
                let region_end_hz = row.get::<_, i64>(3)? as u64;
                Ok(SurveyCandidate { candidate_id: row.get(0)?, center_frequency_hz: row.get::<_, i64>(1)? as u64, region_start_hz, region_end_hz, relative_level_db: row.get(4)?, prominence_db: row.get(5)?, bin_resolution_hz: row.get(6)?, window_indices: serde_json::from_str(&row.get::<_, String>(7)?).unwrap_or_default(), explanation: row.get(8)?, limitations: serde_json::from_str(&row.get::<_, String>(9)?).unwrap_or_default(), measurements: serde_json::from_str(&row.get::<_, String>(10)?).unwrap_or_default(), observed_passes: serde_json::from_str(&row.get::<_, String>(11)?).unwrap_or_default(), within_requested_range: survey_start.zip(survey_end).map_or(true, |(start, end)| region_end_hz >= start && region_start_hz <= end) })
            }).map_err(db_error)?.map(|row| row.map_err(db_error)).collect::<Result<Vec<_>, _>>()?;
            Ok(Some(JournalSessionDetail { session, observations, survey_windows, survey_candidates }))
        })
    }

    pub fn lab_capture_path(&self, capture_id: &str) -> Result<PathBuf, String> {
        if capture_id.is_empty()
            || capture_id.contains('/')
            || capture_id.contains('\\')
            || capture_id.contains("..")
        {
            return Err("invalid laboratory capture id".into());
        }
        let directory = self
            .path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("lab-captures");
        fs::create_dir_all(&directory)
            .map_err(|e| format!("could not create laboratory capture directory: {e}"))?;
        Ok(directory.join(format!("{capture_id}.iq")))
    }

    fn reconcile_unlinked_live_captures(&self) -> Result<(), String> {
        let ids = self.with_connection(|connection| {
            let mut statement = connection.prepare("SELECT capture_id, source_name FROM lab_captures WHERE source_name LIKE 'rtl_sdr live capture %' AND capture_id NOT IN (SELECT capture_id FROM sessions WHERE capture_id IS NOT NULL)").map_err(db_error)?;
            statement.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))).map_err(db_error)?.map(|row| row.map_err(db_error)).collect::<Result<Vec<_>, _>>()
        })?;
        for (id, source_name) in ids {
            let Some(run_id) = source_name
                .strip_prefix("rtl_sdr live capture ")
                .and_then(|name| name.strip_suffix(".cu8"))
            else {
                continue;
            };
            self.with_connection(|connection| connection.execute("UPDATE sessions SET capture_id = ?2 WHERE run_id = ?1 AND source_kind = 'iq_capture_live' AND capture_id IS NULL", params![run_id, id]).map(|_| ()).map_err(db_error))?;
        }
        Ok(())
    }

    pub fn insert_lab_capture(&self, capture: &LabCapture) -> Result<(), String> {
        let corrections =
            serde_json::to_string(&capture.parameter_corrections).map_err(|e| e.to_string())?;
        self.with_connection(|connection| connection.execute("INSERT INTO lab_captures (capture_id,interpretation_key,title,source_kind,source_name,data_sha256,data_bytes,datatype,sample_rate_hz,center_frequency_hz,sample_count,duration_seconds,notes,imported_at_ms,integrity,parameter_corrections) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16)", params![capture.capture_id, capture.interpretation_key, capture.title, capture.source_kind, capture.source_name, capture.data_sha256, capture.data_bytes as i64, capture.datatype, capture.sample_rate_hz, capture.center_frequency_hz, capture.sample_count as i64, capture.duration_seconds, capture.notes, capture.imported_at_ms, capture.integrity, corrections]).map(|_| ()).map_err(db_error))
    }
    pub fn update_lab_capture(&self, capture: &LabCapture) -> Result<(), String> {
        self.with_connection(|connection| {
            let updated = connection
                .execute(
                    "UPDATE lab_captures SET title = ?2, notes = ?3 WHERE capture_id = ?1",
                    params![capture.capture_id, capture.title, capture.notes],
                )
                .map_err(db_error)?;
            if updated != 1 {
                return Err("Recording reference was not found.".into());
            }
            Ok(())
        })
    }
    pub fn get_lab_capture(&self, id: &str) -> Result<Option<LabCapture>, String> {
        self.with_connection(|connection| connection.query_row("SELECT capture_id,interpretation_key,title,source_kind,source_name,data_sha256,data_bytes,datatype,sample_rate_hz,center_frequency_hz,sample_count,duration_seconds,notes,imported_at_ms,integrity,parameter_corrections FROM lab_captures WHERE capture_id = ?1", params![id], lab_capture_from_row).optional().map_err(db_error))
    }
    pub fn list_lab_captures(&self) -> Result<Vec<LabCapture>, String> {
        self.with_connection(|connection| { let mut statement = connection.prepare("SELECT capture_id,interpretation_key,title,source_kind,source_name,data_sha256,data_bytes,datatype,sample_rate_hz,center_frequency_hz,sample_count,duration_seconds,notes,imported_at_ms,integrity,parameter_corrections FROM lab_captures ORDER BY imported_at_ms DESC").map_err(db_error)?; statement.query_map([], lab_capture_from_row).map_err(db_error)?.map(|row| row.map_err(db_error)).collect() })
    }
    pub fn save_lab_notes(&self, id: &str, title: &str, notes: &str) -> Result<LabCapture, String> {
        if title.trim().is_empty() || title.len() > 160 {
            return Err("Laboratory title must be between 1 and 160 characters.".into());
        }
        if notes.len() > 4000 {
            return Err("Laboratory notes must be at most 4000 characters.".into());
        }
        self.with_connection(|connection| { let updated = connection.execute("UPDATE lab_captures SET title = ?2, notes = ?3 WHERE capture_id = ?1", params![id, title.trim(), notes]) .map_err(db_error)?; if updated != 1 { return Err("Recording reference was not found.".into()); } connection.query_row("SELECT capture_id,interpretation_key,title,source_kind,source_name,data_sha256,data_bytes,datatype,sample_rate_hz,center_frequency_hz,sample_count,duration_seconds,notes,imported_at_ms,integrity,parameter_corrections FROM lab_captures WHERE capture_id = ?1", params![id], lab_capture_from_row).map_err(db_error) })
    }

    pub fn update_lab_capture_parameters(&self, capture: &LabCapture) -> Result<(), String> {
        let corrections =
            serde_json::to_string(&capture.parameter_corrections).map_err(|e| e.to_string())?;
        self.with_connection(|connection| connection.execute("UPDATE lab_captures SET sample_rate_hz = ?2, center_frequency_hz = ?3, duration_seconds = ?4, parameter_corrections = ?5 WHERE capture_id = ?1", params![capture.capture_id, capture.sample_rate_hz, capture.center_frequency_hz, capture.duration_seconds, corrections]).map(|_| ()).map_err(db_error))
    }

    pub fn save_lab_feature_analysis(&self, analysis: &FeatureAnalysis) -> Result<(), String> {
        let parameters = serde_json::to_string(&serde_json::json!({
            "fftSize": analysis.fft_size,
            "hopSize": analysis.hop_size,
            "window": analysis.window,
            "featureSchemaVersion": analysis.feature_schema_version,
            "algorithmVersion": analysis.algorithm_version,
        })).map_err(|e| e.to_string())?;
        let coverage = serde_json::to_string(&serde_json::json!({
            "windowStarts": analysis.window_starts,
            "startSample": analysis.coverage_start_sample,
            "endSample": analysis.coverage_end_sample,
            "spectralLowerHz": analysis.spectral_lower_hz,
            "spectralUpperHz": analysis.spectral_upper_hz,
        })).map_err(|e| e.to_string())?;
        let features = serde_json::to_string(analysis).map_err(|e| e.to_string())?;
        let warnings = serde_json::to_string(&analysis.warnings).map_err(|e| e.to_string())?;
        self.with_connection(|connection| connection.execute(
            "INSERT OR REPLACE INTO lab_feature_analyses (analysis_id,capture_id,source_sha256,feature_schema_version,algorithm_version,parameters_json,coverage_json,features_json,warnings_json,created_at_ms) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![analysis.analysis_id, analysis.capture.capture_id, analysis.source_sha256, analysis.feature_schema_version, analysis.algorithm_version, parameters, coverage, features, warnings, crate::spectrum_lab::now_ms()],
        ).map(|_| ()).map_err(db_error))
    }

    pub fn get_lab_feature_analysis(&self, id: &str) -> Result<Option<FeatureAnalysis>, String> {
        self.with_connection(|connection| connection.query_row(
            "SELECT features_json FROM lab_feature_analyses WHERE analysis_id = ?1",
            params![id],
            |row| row.get::<_, String>(0),
        ).optional().map_err(db_error)?.map(|json| serde_json::from_str(&json).map_err(|e| format!("stored feature analysis is invalid: {e}"))).transpose())
    }

    pub fn list_lab_feature_analyses(&self, capture_id: &str) -> Result<Vec<FeatureAnalysis>, String> {
        self.with_connection(|connection| {
            let mut statement = connection.prepare("SELECT features_json FROM lab_feature_analyses WHERE capture_id = ?1 ORDER BY created_at_ms DESC").map_err(db_error)?;
            let rows = statement.query_map(params![capture_id], |row| row.get::<_, String>(0)).map_err(db_error)?;
            let mut analyses = Vec::new();
            for row in rows {
                let json = row.map_err(db_error)?;
                analyses.push(serde_json::from_str(&json).map_err(|e| format!("stored feature analysis is invalid: {e}"))?);
            }
            Ok(analyses)
        })
    }

    pub fn save_satdump_import(&self, import: &SatDumpImport) -> Result<SatDumpImport, String> {
        let unknowns_json = serde_json::to_string(&import.unknowns).map_err(|e| e.to_string())?;
        self.with_connection(|connection| {
            connection.execute(
                "INSERT OR IGNORE INTO satdump_imports (import_id,source_path,source_kind,imported_at_ms,total_files,supported_files,decoded_product_count,image_product_count,unknowns_json) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![import.import_id, import.source_path, import.source_kind, import.imported_at_ms, import.total_files as i64, import.supported_files as i64, import.decoded_product_count as i64, import.image_product_count as i64, unknowns_json],
            ).map_err(db_error)?;
            for file in &import.files {
                connection.execute(
                    "INSERT OR IGNORE INTO satdump_files (file_id,import_id,relative_path,source_path,byte_size,data_sha256,kind,status,metadata_json,product_type,product_instrument,decoded_product,image_product,available,error) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
                    params![file.file_id, import.import_id, file.relative_path, file.source_path, file.byte_size as i64, file.data_sha256, file.kind, file.status, file.metadata_json, file.product_type, file.product_instrument, file.decoded_product as i64, file.image_product as i64, file.available as i64, file.error],
                ).map_err(db_error)?;
            }
            self.get_satdump_import_connection(connection, &import.import_id)?.ok_or_else(|| "SatDump import was not available after persistence.".to_string())
        })
    }

    fn get_satdump_import_connection(&self, connection: &Connection, id: &str) -> Result<Option<SatDumpImport>, String> {
        let Some(import) = connection.query_row("SELECT import_id,source_path,source_kind,imported_at_ms,total_files,supported_files,decoded_product_count,image_product_count,unknowns_json FROM satdump_imports WHERE import_id=?1", params![id], |row| Ok(SatDumpImport { import_id: row.get(0)?, source_path: row.get(1)?, source_kind: row.get(2)?, imported_at_ms: row.get(3)?, total_files: row.get::<_, i64>(4)? as usize, supported_files: row.get::<_, i64>(5)? as usize, decoded_product_count: row.get::<_, i64>(6)? as usize, image_product_count: row.get::<_, i64>(7)? as usize, unknowns: serde_json::from_str(&row.get::<_, String>(8)?).unwrap_or_default(), files: Vec::new() })).optional().map_err(db_error)? else { return Ok(None); };
        let mut statement = connection.prepare("SELECT file_id,relative_path,source_path,byte_size,data_sha256,kind,status,metadata_json,product_type,product_instrument,decoded_product,image_product,available,error FROM satdump_files WHERE import_id=?1 ORDER BY relative_path").map_err(db_error)?;
        let mut files = statement.query_map(params![id], |row| Ok(SatDumpFile { file_id: row.get(0)?, relative_path: row.get(1)?, source_path: row.get(2)?, byte_size: row.get::<_, i64>(3)? as usize, data_sha256: row.get(4)?, kind: row.get(5)?, status: row.get(6)?, metadata_json: row.get(7)?, product_type: row.get(8)?, product_instrument: row.get(9)?, decoded_product: row.get::<_, i64>(10)? != 0, image_product: row.get::<_, i64>(11)? != 0, available: row.get::<_, i64>(12)? != 0, error: row.get(13)? })).map_err(db_error)?.map(|row| row.map_err(db_error)).collect::<Result<Vec<_>, _>>()?;
        for file in &mut files {
            file.available = std::path::Path::new(&file.source_path).is_file();
            if !file.available && file.error.is_none() { file.error = Some("Original source file is missing or moved.".into()); }
        }
        Ok(Some(SatDumpImport { files, ..import }))
    }

    pub fn list_satdump_imports(&self) -> Result<Vec<SatDumpImport>, String> {
        self.with_connection(|connection| { let ids = connection.prepare("SELECT import_id FROM satdump_imports ORDER BY imported_at_ms DESC").map_err(db_error)?.query_map([], |row| row.get::<_, String>(0)).map_err(db_error)?.map(|row| row.map_err(db_error)).collect::<Result<Vec<_>, _>>()?; ids.into_iter().map(|id| self.get_satdump_import_connection(connection, &id)?.ok_or_else(|| "SatDump import disappeared while listing.".into())).collect() })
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

    pub fn list_investigations(
        &self,
        include_archived: bool,
    ) -> Result<Vec<Investigation>, String> {
        self.with_connection(|connection| {
            let sql = "SELECT investigation_id,title,description,frequency_hz,range_start_hz,range_end_hz,identity_status,archived,created_at_ms,updated_at_ms,(SELECT COUNT(*) FROM research_entries e WHERE e.investigation_id=i.investigation_id),(SELECT COUNT(*) FROM investigation_evidence e WHERE e.investigation_id=i.investigation_id) FROM investigations i WHERE (?1 OR archived = 0) ORDER BY updated_at_ms DESC";
            let mut statement = connection.prepare(sql).map_err(db_error)?;
            statement.query_map(params![include_archived as i64], investigation_from_row).map_err(db_error)?.map(|row| row.map_err(db_error)).collect()
        })
    }

    pub fn get_investigation(
        &self,
        investigation_id: &str,
    ) -> Result<Option<InvestigationDetail>, String> {
        self.with_connection(|connection| {
            let investigation = connection.query_row("SELECT investigation_id,title,description,frequency_hz,range_start_hz,range_end_hz,identity_status,archived,created_at_ms,updated_at_ms,(SELECT COUNT(*) FROM research_entries e WHERE e.investigation_id=investigations.investigation_id),(SELECT COUNT(*) FROM investigation_evidence e WHERE e.investigation_id=investigations.investigation_id) FROM investigations WHERE investigation_id=?1", params![investigation_id], investigation_from_row).optional().map_err(db_error)?;
            let Some(investigation) = investigation else { return Ok(None); };
            let mut entries = connection.prepare("SELECT entry_id,investigation_id,entry_type,body,hypothesis_status,created_at_ms,edited_at_ms FROM research_entries WHERE investigation_id=?1 ORDER BY created_at_ms").map_err(db_error)?;
            let entries = entries.query_map(params![investigation_id], research_entry_from_row).map_err(db_error)?.map(|row| row.map_err(db_error)).collect::<Result<Vec<_>, _>>()?;
            let mut links = connection.prepare("SELECT source_type,source_id FROM investigation_evidence WHERE investigation_id=?1 ORDER BY linked_at_ms").map_err(db_error)?;
            let ids = links.query_map(params![investigation_id], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))).map_err(db_error)?.map(|row| row.map_err(db_error)).collect::<Result<Vec<_>, _>>()?;
            let evidence = ids.iter().map(|(source_type, source_id)| load_evidence(connection, source_type, source_id)).collect::<Result<Vec<_>, _>>()?;
            let field_guide = build_field_guide(&evidence);
            let research_summary = build_research_summary(&evidence);
            let experiments = self.load_experiments(connection, investigation_id)?;
            Ok(Some(InvestigationDetail { investigation, entries, evidence, field_guide, field_guide_version: "field-guide-2".into(), research_summary, experiments }))
        })
    }

    fn load_experiments(
        &self,
        connection: &Connection,
        investigation_id: &str,
    ) -> Result<Vec<ResearchExperiment>, String> {
        let mut statement = connection.prepare("SELECT experiment_id,investigation_id,template_id,template_version,question,purpose,method,expected_observations,limitations,notes,planned_settings_json,status,created_at_ms,updated_at_ms,started_at_ms,ended_at_ms FROM research_experiments WHERE investigation_id=?1 ORDER BY created_at_ms DESC").map_err(db_error)?;
        let rows = statement
            .query_map(params![investigation_id], |row| {
                Ok(ResearchExperiment {
                    experiment_id: row.get(0)?,
                    investigation_id: row.get(1)?,
                    template_id: row.get(2)?,
                    template_version: row.get(3)?,
                    question: row.get(4)?,
                    purpose: row.get(5)?,
                    method: row.get(6)?,
                    expected_observations: row.get(7)?,
                    limitations: row.get(8)?,
                    notes: row.get(9)?,
                    planned_settings: serde_json::from_str(&row.get::<_, String>(10)?)
                        .unwrap_or(serde_json::Value::Object(Default::default())),
                    status: row.get(11)?,
                    created_at_ms: row.get(12)?,
                    updated_at_ms: row.get(13)?,
                    started_at_ms: row.get(14)?,
                    ended_at_ms: row.get(15)?,
                    evidence: Vec::new(),
                    history: Vec::new(),
                    outcome: None,
                    comparisons: Vec::new(),
                })
            })
            .map_err(db_error)?;
        let mut experiments = rows
            .map(|row| row.map_err(db_error))
            .collect::<Result<Vec<_>, _>>()?;
        for experiment in &mut experiments {
            let mut evidence = connection.prepare("SELECT role,source_type,source_id FROM experiment_evidence WHERE experiment_id=?1 ORDER BY source_type,source_id").map_err(db_error)?;
            experiment.evidence = evidence
                .query_map(params![experiment.experiment_id.as_str()], |row| {
                    let source_type: String = row.get(1)?;
                    let source_id: String = row.get(2)?;
                    Ok(ExperimentEvidence {
                        role: row.get(0)?,
                        available: source_is_available(connection, &source_type, &source_id)
                            .unwrap_or(false),
                        source_type,
                        source_id,
                    })
                })
                .map_err(db_error)?
                .map(|row| row.map_err(db_error))
                .collect::<Result<Vec<_>, _>>()?;
            let mut history = connection.prepare("SELECT history_id,event_type,from_status,to_status,note,created_at_ms FROM experiment_history WHERE experiment_id=?1 ORDER BY history_id").map_err(db_error)?;
            experiment.history = history
                .query_map(params![experiment.experiment_id.as_str()], |row| {
                    Ok(ExperimentHistory {
                        history_id: row.get(0)?,
                        event_type: row.get(1)?,
                        from_status: row.get(2)?,
                        to_status: row.get(3)?,
                        note: row.get(4)?,
                        created_at_ms: row.get(5)?,
                    })
                })
                .map_err(db_error)?
                .map(|row| row.map_err(db_error))
                .collect::<Result<Vec<_>, _>>()?;
            experiment.outcome = connection.query_row("SELECT outcome_id,summary,evidence_state,recorded_at_ms FROM experiment_outcomes WHERE experiment_id=?1 ORDER BY recorded_at_ms DESC LIMIT 1", params![experiment.experiment_id.as_str()], |row| Ok(ExperimentOutcome { outcome_id: row.get(0)?, summary: row.get(1)?, evidence_state: row.get(2)?, recorded_at_ms: row.get(3)? })).optional().map_err(db_error)?;
            let mut comparisons = connection.prepare("SELECT comparison_id,baseline_source_type,baseline_source_id,follow_up_source_type,follow_up_source_id,assessment,values_json,limitations_json,recommendations_json,algorithm_version,created_at_ms FROM experiment_comparisons WHERE experiment_id=?1 ORDER BY created_at_ms DESC").map_err(db_error)?;
            experiment.comparisons = comparisons
                .query_map(params![experiment.experiment_id.as_str()], |row| {
                    let baseline_type: String = row.get(1)?;
                    let baseline_id: String = row.get(2)?;
                    let follow_type: String = row.get(3)?;
                    let follow_id: String = row.get(4)?;
                    Ok((ExperimentComparison {
                        comparison_id: row.get(0)?,
                        experiment_id: experiment.experiment_id.clone(),
                        baseline: ExperimentEvidence {
                            role: "baseline".into(),
                            source_type: baseline_type.clone(),
                            source_id: baseline_id.clone(),
                            available: source_is_available(
                                connection,
                                &baseline_type,
                                &baseline_id,
                            )
                            .unwrap_or(false),
                        },
                        follow_up: ExperimentEvidence {
                            role: "follow_up".into(),
                            source_type: follow_type.clone(),
                            source_id: follow_id.clone(),
                            available: source_is_available(connection, &follow_type, &follow_id)
                                .unwrap_or(false),
                        },
                        assessment: row.get(5)?,
                        values: serde_json::from_str(&row.get::<_, String>(6)?).unwrap_or_default(),
                        limitations: serde_json::from_str(&row.get::<_, String>(7)?)
                            .unwrap_or_default(),
                        recommendations: serde_json::from_str(&row.get::<_, String>(8)?)
                            .unwrap_or_default(),
                        algorithm_version: row.get(9)?,
                        created_at_ms: row.get(10)?,
                        learning: None,
                    },))
                })
                .map_err(db_error)?
                .map(|row| row.map_err(db_error))
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .map(|(comparison,)| comparison)
                .collect();
            for comparison in &mut experiment.comparisons {
                comparison.learning = connection.query_row("SELECT learning_id,question,interpretation,hypothesis_status,next_investigation,created_at_ms,updated_at_ms FROM experiment_learnings WHERE comparison_id=?1", params![comparison.comparison_id.as_str()], |row| Ok(ExperimentLearning { learning_id: row.get(0)?, question: row.get(1)?, interpretation: row.get(2)?, hypothesis_status: row.get(3)?, next_investigation: row.get(4)?, created_at_ms: row.get(5)?, updated_at_ms: row.get(6)? })).optional().map_err(db_error)?;
            }
        }
        Ok(experiments)
    }

    pub fn create_experiment(
        &self,
        investigation_id: &str,
        request: &CreateExperimentRequest,
    ) -> Result<String, String> {
        validate_experiment_request(request)?;
        let experiment_id = format!("experiment-{}-{}", now_ms(), unique_suffix());
        let now = now_ms();
        let settings = serde_json::to_string(&request.planned_settings)
            .map_err(|error| format!("could not encode planned settings: {error}"))?;
        self.with_connection(|connection| {
            let transaction = connection.unchecked_transaction().map_err(db_error)?;
            let exists: Option<String> = transaction.query_row("SELECT investigation_id FROM investigations WHERE investigation_id=?1", params![investigation_id], |row| row.get(0)).optional().map_err(db_error)?;
            if exists.is_none() { return Err("investigation was not found".into()); }
            transaction.execute("INSERT INTO research_experiments(experiment_id,investigation_id,template_id,template_version,question,purpose,method,expected_observations,limitations,notes,planned_settings_json,status,created_at_ms,updated_at_ms) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,'planned',?12,?12)", params![experiment_id, investigation_id, request.template_id, request.template_version, request.question.trim(), request.purpose.trim(), request.method.trim(), request.expected_observations.trim(), request.limitations.trim(), request.notes.trim(), settings, now]).map_err(db_error)?;
            transaction.execute("INSERT INTO experiment_history(experiment_id,event_type,to_status,note,created_at_ms) VALUES(?1,'created','planned',?2,?3)", params![experiment_id, request.template_id.as_deref().map(|id| format!("Template suggestion: {id}")), now]).map_err(db_error)?;
            for item in &request.evidence { link_experiment_evidence(&transaction, &experiment_id, item, "motivation")?; }
            transaction.commit().map_err(db_error)?;
            Ok(experiment_id)
        })
    }

    pub fn record_experiment_outcome(
        &self,
        experiment_id: &str,
        request: &RecordExperimentOutcomeRequest,
    ) -> Result<(), String> {
        validate_outcome_request(request)?;
        self.with_connection(|connection| {
            let transaction = connection.unchecked_transaction().map_err(db_error)?;
            let current: Option<String> = transaction.query_row("SELECT status FROM research_experiments WHERE experiment_id=?1", params![experiment_id], |row| row.get(0)).optional().map_err(db_error)?;
            let Some(current) = current else { return Err("experiment was not found".into()); };
            if !valid_experiment_transition(&current, &request.status) { return Err(format!("cannot move experiment from {current} to {}", request.status)); }
            if !request.evidence.is_empty() && request.status != "completed" {
                return Err("only a completed experiment may attach output evidence".into());
            }
            let now = now_ms();
            let ended = matches!(request.status.as_str(), "completed" | "inconclusive" | "canceled" | "failed");
            transaction.execute("UPDATE research_experiments SET status=?2,updated_at_ms=?3,started_at_ms=CASE WHEN ?2='in_progress' AND started_at_ms IS NULL THEN ?3 ELSE started_at_ms END,ended_at_ms=CASE WHEN ?4 THEN ?3 ELSE ended_at_ms END WHERE experiment_id=?1", params![experiment_id, request.status, now, ended]).map_err(db_error)?;
            transaction.execute("INSERT INTO experiment_history(experiment_id,event_type,from_status,to_status,note,created_at_ms) VALUES(?1,'status_changed',?2,?3,?4,?5)", params![experiment_id, current, request.status, request.summary.trim(), now]).map_err(db_error)?;
            let outcome_id = format!("outcome-{}-{}", now, unique_suffix());
            transaction.execute("INSERT INTO experiment_outcomes(outcome_id,experiment_id,summary,evidence_state,recorded_at_ms) VALUES(?1,?2,?3,?4,?5)", params![outcome_id, experiment_id, request.summary.trim(), request.evidence_state, now]).map_err(db_error)?;
            for item in &request.evidence { link_experiment_evidence(&transaction, experiment_id, item, "output")?; }
            transaction.commit().map_err(db_error)
        })
    }

    pub fn attach_experiment_evidence(
        &self,
        experiment_id: &str,
        evidence: &[EvidenceInput],
    ) -> Result<(), String> {
        if evidence.is_empty() {
            return Err("select at least one authentic output evidence record".into());
        }
        self.with_connection(|connection| {
            let transaction = connection.unchecked_transaction().map_err(db_error)?;
            let exists: Option<String> = transaction
                .query_row(
                    "SELECT experiment_id FROM research_experiments WHERE experiment_id=?1",
                    params![experiment_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(db_error)?;
            if exists.is_none() {
                return Err("experiment was not found".into());
            }
            for item in evidence {
                if !source_is_output_available(&transaction, &item.source_type, &item.source_id)? {
                    return Err(format!(
                        "output evidence {}:{} is missing, incomplete, synthetic, or not eligible",
                        item.source_type, item.source_id
                    ));
                }
                let already_linked: i64 = transaction
                    .query_row(
                        "SELECT COUNT(*) FROM experiment_evidence WHERE experiment_id=?1 AND role='output' AND source_type=?2 AND source_id=?3",
                        params![experiment_id, item.source_type, item.source_id],
                        |row| row.get(0),
                    )
                    .map_err(db_error)?;
                if already_linked != 0 {
                    return Err(format!(
                        "output evidence {}:{} is already attached",
                        item.source_type, item.source_id
                    ));
                }
                transaction
                    .execute(
                        "INSERT INTO experiment_evidence(experiment_id,role,source_type,source_id) VALUES(?1,'output',?2,?3)",
                        params![experiment_id, item.source_type, item.source_id],
                    )
                    .map_err(db_error)?;
            }
            transaction
                .execute(
                    "INSERT INTO experiment_history(experiment_id,event_type,note,created_at_ms) VALUES(?1,'output_attached',?2,?3)",
                    params![experiment_id, format!("Attached {} authentic output record(s) after user review.", evidence.len()), now_ms()],
                )
                .map_err(db_error)?;
            transaction.commit().map_err(db_error)
        })
    }

    pub fn create_experiment_comparison(
        &self,
        experiment_id: &str,
        request: &CreateExperimentComparisonRequest,
    ) -> Result<ExperimentComparison, String> {
        self.with_connection(|connection| {
            let exists: Option<String> = connection.query_row("SELECT experiment_id FROM research_experiments WHERE experiment_id=?1", params![experiment_id], |row| row.get(0)).optional().map_err(db_error)?;
            if exists.is_none() { return Err("experiment was not found".into()); }
            let comparison = compare_evidence(connection, experiment_id, request)?;
            let values = serde_json::to_string(&comparison.values).map_err(|error| error.to_string())?;
            let limitations = serde_json::to_string(&comparison.limitations).map_err(|error| error.to_string())?;
            let recommendations = serde_json::to_string(&comparison.recommendations).map_err(|error| error.to_string())?;
            let transaction = connection.unchecked_transaction().map_err(db_error)?;
            transaction.execute("INSERT INTO experiment_comparisons(comparison_id,experiment_id,baseline_source_type,baseline_source_id,follow_up_source_type,follow_up_source_id,assessment,values_json,limitations_json,recommendations_json,algorithm_version,created_at_ms) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)", params![comparison.comparison_id, experiment_id, comparison.baseline.source_type, comparison.baseline.source_id, comparison.follow_up.source_type, comparison.follow_up.source_id, comparison.assessment, values, limitations, recommendations, comparison.algorithm_version, comparison.created_at_ms]).map_err(db_error)?;
            link_experiment_evidence(&transaction, experiment_id, &request.baseline, "comparison")?;
            link_experiment_evidence(&transaction, experiment_id, &request.follow_up, "comparison")?;
            transaction.execute("INSERT INTO experiment_history(experiment_id,event_type,note,created_at_ms) VALUES(?1,'comparison_recorded',?2,?3)", params![experiment_id, format!("Compared {}:{} with {}:{} using {}.", request.baseline.source_type, request.baseline.source_id, request.follow_up.source_type, request.follow_up.source_id, COMPARISON_ALGORITHM), comparison.created_at_ms]).map_err(db_error)?;
            transaction.commit().map_err(db_error)?;
            Ok(comparison)
        })
    }

    pub fn save_experiment_learning(
        &self,
        comparison_id: &str,
        request: &SaveExperimentLearningRequest,
    ) -> Result<(), String> {
        validate_learning_request(request)?;
        self.with_connection(|connection| {
            let exists: Option<String> = connection.query_row("SELECT comparison_id FROM experiment_comparisons WHERE comparison_id=?1", params![comparison_id], |row| row.get(0)).optional().map_err(db_error)?;
            if exists.is_none() { return Err("comparison was not found".into()); }
            let now = now_ms();
            let learning_id = format!("learning-{}-{}", now, unique_suffix());
            connection.execute("INSERT INTO experiment_learnings(learning_id,comparison_id,question,interpretation,hypothesis_status,next_investigation,created_at_ms,updated_at_ms) VALUES(?1,?2,?3,?4,?5,?6,?7,?7) ON CONFLICT(comparison_id) DO UPDATE SET question=excluded.question,interpretation=excluded.interpretation,hypothesis_status=excluded.hypothesis_status,next_investigation=excluded.next_investigation,updated_at_ms=excluded.updated_at_ms", params![learning_id, comparison_id, request.question.trim(), request.interpretation.trim(), request.hypothesis_status, request.next_investigation.trim(), now]).map_err(db_error)?;
            Ok(())
        })
    }

    pub fn list_evidence(&self) -> Result<Vec<EvidenceReference>, String> {
        self.with_connection(|connection| {
            let mut output = Vec::new();
            let mut sessions = connection.prepare("SELECT run_id,source_kind,created_at_ms,configured_frequency_hz,effective_plan_json,outcome FROM sessions ORDER BY created_at_ms DESC").map_err(db_error)?;
            let session_rows = sessions.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, i64>(2)?, row.get::<_, i64>(3)?, row.get::<_, String>(4)?, row.get::<_, Option<String>>(5)?))).map_err(db_error)?;
            for row in session_rows {
                let (id, kind, created, frequency, plan_json, outcome) = row.map_err(db_error)?;
                let plan: serde_json::Value = serde_json::from_str(&plan_json).unwrap_or_default();
                let start = plan.get("startFrequencyHz").and_then(serde_json::Value::as_i64);
                let end = plan.get("endFrequencyHz").and_then(serde_json::Value::as_i64);
                let survey = kind == "rf_survey_live";
                let completed_windows = if survey { Some(connection.query_row("SELECT COUNT(*) FROM survey_windows WHERE run_id=?1 AND status='completed'", params![id], |r| r.get::<_, i64>(0)).map_err(db_error)? as usize) } else { None };
                let candidate_count = if survey { Some(connection.query_row("SELECT COUNT(*) FROM survey_candidates WHERE run_id=?1", params![id], |r| r.get::<_, i64>(0)).map_err(db_error)? as usize) } else { None };
                output.push(EvidenceReference { source_type: "journal_session".into(), source_id: id.clone(), title: format!("{} session {id}", kind.replace('_', " ")), recorded_at_ms: Some(created), frequency_hz: Some(frequency as f64), range_start_hz: start, range_end_hz: end, summary: format!("Outcome: {}", outcome.clone().unwrap_or_else(|| "in progress".into())), quality: kind, available: true, journal_run_id: Some(id.clone()), survey_run_id: if survey { Some(id.clone()) } else { None }, session_outcome: outcome, survey_passes: plan.get("passes").and_then(serde_json::Value::as_u64).map(|v| v as usize), survey_completed_windows: completed_windows, survey_candidate_count: candidate_count, observed_pass_count: None, prominence_db: None, capture_datatype: None, capture_sample_rate_hz: None, capture_duration_seconds: None });
            }
            let mut captures = connection.prepare("SELECT capture_id,title,imported_at_ms,center_frequency_hz,integrity,source_kind,datatype,sample_rate_hz,duration_seconds FROM lab_captures WHERE source_kind != 'generated_synthetic_fixture' ORDER BY imported_at_ms DESC").map_err(db_error)?;
            let capture_rows = captures.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, i64>(2)?, row.get::<_, Option<f64>>(3)?, row.get::<_, String>(4)?, row.get::<_, String>(5)?, row.get::<_, String>(6)?, row.get::<_, f64>(7)?, row.get::<_, f64>(8)?))).map_err(db_error)?;
            for row in capture_rows { let (id,title,at,frequency,integrity,kind,datatype,sample_rate,duration)=row.map_err(db_error)?; output.push(EvidenceReference { source_type: "lab_capture".into(), source_id: id, title, recorded_at_ms: Some(at), frequency_hz: frequency, range_start_hz: None, range_end_hz: None, summary: format!("{kind}; {integrity}"), quality: integrity.clone(), available: integrity == "verified_at_import", journal_run_id: None, survey_run_id: None, session_outcome: None, survey_passes: None, survey_completed_windows: None, survey_candidate_count: None, observed_pass_count: None, prominence_db: None, capture_datatype: Some(datatype), capture_sample_rate_hz: Some(sample_rate), capture_duration_seconds: Some(duration) }); }
            let mut observations = connection.prepare("SELECT observation_id,model,receipt_timestamp_ms,configured_frequency_hz,source_kind,session_id FROM observations ORDER BY receipt_timestamp_ms DESC").map_err(db_error)?;
            let rows = observations.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?, row.get::<_, i64>(2)?, row.get::<_, Option<i64>>(3)?, row.get::<_, String>(4)?, row.get::<_, String>(5)?))).map_err(db_error)?;
            for row in rows { let (id,model,at,frequency,kind,session_id)=row.map_err(db_error)?; output.push(EvidenceReference { source_type: "observation".into(), source_id: id, title: model.unwrap_or_else(|| "rtl_433 observation".into()), recorded_at_ms: Some(at), frequency_hz: frequency.map(|v| v as f64), range_start_hz: None, range_end_hz: None, summary: "Decoded JSON observation; protocol fields remain observations, not identity proof.".into(), quality: kind, available: true, journal_run_id: Some(session_id), survey_run_id: None, session_outcome: None, survey_passes: None, survey_completed_windows: None, survey_candidate_count: None, observed_pass_count: None, prominence_db: None, capture_datatype: None, capture_sample_rate_hz: None, capture_duration_seconds: None }); }
            let mut candidates = connection.prepare("SELECT c.candidate_id,c.run_id,c.center_frequency_hz,c.region_start_hz,c.region_end_hz,s.created_at_ms,c.prominence_db,c.observed_passes_json,s.outcome FROM survey_candidates c JOIN sessions s ON s.run_id=c.run_id WHERE s.source_kind='rf_survey_live' ORDER BY s.created_at_ms DESC").map_err(db_error)?;
            let rows = candidates.query_map([], |row| Ok((row.get::<_, String>(0)?,row.get::<_, String>(1)?,row.get::<_, i64>(2)?,row.get::<_, i64>(3)?,row.get::<_, i64>(4)?,row.get::<_, i64>(5)?,row.get::<_, f64>(6)?,row.get::<_, String>(7)?,row.get::<_, Option<String>>(8)?))).map_err(db_error)?;
            for row in rows { let (id,run_id,center,start,end,at,prominence,observed_passes_json,outcome)=row.map_err(db_error)?; let observed_pass_count = serde_json::from_str::<Vec<usize>>(&observed_passes_json).ok().map(|passes| passes.len()); output.push(EvidenceReference { source_type: "survey_candidate".into(), source_id: id, title: format!("Measured candidate near {:.6} MHz", center as f64 / 1_000_000.0), recorded_at_ms: Some(at), frequency_hz: Some(center as f64), range_start_hz: Some(start), range_end_hz: Some(end), summary: "Relative, uncalibrated spectral candidate from a bounded sequential survey.".into(), quality: "rf_survey_live".into(), available: true, journal_run_id: Some(run_id.clone()), survey_run_id: Some(run_id), session_outcome: outcome, survey_passes: None, survey_completed_windows: None, survey_candidate_count: Some(1), observed_pass_count, prominence_db: Some(prominence), capture_datatype: None, capture_sample_rate_hz: None, capture_duration_seconds: None }); }
            Ok(output)
        })
    }

    pub fn create_investigation(
        &self,
        request: &CreateInvestigationRequest,
    ) -> Result<String, String> {
        validate_investigation(request)?;
        let id = format!("investigation-{}-{}", now_ms(), unique_suffix());
        let now = now_ms();
        self.with_connection(|connection| {
            let transaction = connection.unchecked_transaction().map_err(db_error)?;
            transaction.execute("INSERT INTO investigations (investigation_id,title,description,frequency_hz,range_start_hz,range_end_hz,identity_status,archived,created_at_ms,updated_at_ms) VALUES (?1,?2,?3,?4,?5,?6,?7,0,?8,?8)", params![id,request.title.trim(),request.description.as_deref().map(str::trim).filter(|v|!v.is_empty()),request.frequency_hz,request.range_start_hz,request.range_end_hz,request.identity_status,now]).map_err(db_error)?;
            for evidence in &request.evidence { link_evidence(&transaction, &id, &evidence.source_type, &evidence.source_id)?; }
            transaction.commit().map_err(db_error)?;
            Ok(id)
        })
    }

    pub fn update_investigation(
        &self,
        investigation_id: &str,
        request: &UpdateInvestigationRequest,
    ) -> Result<(), String> {
        validate_investigation(&CreateInvestigationRequest {
            title: request.title.clone(),
            description: request.description.clone(),
            frequency_hz: request.frequency_hz,
            range_start_hz: request.range_start_hz,
            range_end_hz: request.range_end_hz,
            identity_status: request.identity_status.clone(),
            evidence: Vec::new(),
        })?;
        self.with_connection(|connection| { let updated=connection.execute("UPDATE investigations SET title=?2,description=?3,frequency_hz=?4,range_start_hz=?5,range_end_hz=?6,identity_status=?7,updated_at_ms=?8 WHERE investigation_id=?1",params![investigation_id,request.title.trim(),request.description.as_deref().map(str::trim).filter(|v|!v.is_empty()),request.frequency_hz,request.range_start_hz,request.range_end_hz,request.identity_status,now_ms()]).map_err(db_error)?; if updated != 1 { return Err("investigation was not found".into()); } Ok(()) })
    }

    pub fn archive_investigation(
        &self,
        investigation_id: &str,
        archived: bool,
    ) -> Result<(), String> {
        self.with_connection(|connection| { let updated=connection.execute("UPDATE investigations SET archived=?2,updated_at_ms=?3 WHERE investigation_id=?1",params![investigation_id,archived as i64,now_ms()]).map_err(db_error)?; if updated != 1 { return Err("investigation was not found".into()); } Ok(()) })
    }

    pub fn add_research_entry(
        &self,
        investigation_id: &str,
        request: &CreateResearchEntryRequest,
    ) -> Result<String, String> {
        if request.body.trim().is_empty() || request.body.len() > 8000 {
            return Err("research entry must be between 1 and 8000 characters".into());
        }
        if !matches!(
            request.entry_type.as_str(),
            "hypothesis" | "observation" | "question" | "conclusion" | "note"
        ) {
            return Err("unsupported research entry type".into());
        }
        if request.entry_type == "hypothesis"
            && request.hypothesis_status.as_deref().is_some_and(|v| {
                !matches!(
                    v,
                    "untested" | "supported" | "contradicted" | "inconclusive"
                )
            })
        {
            return Err("unsupported hypothesis status".into());
        }
        let id = format!("entry-{}-{}", now_ms(), unique_suffix());
        let now = now_ms();
        self.with_connection(|connection| { let exists:Option<String>=connection.query_row("SELECT investigation_id FROM investigations WHERE investigation_id=?1",params![investigation_id],|r|r.get(0)).optional().map_err(db_error)?; if exists.is_none(){return Err("investigation was not found".into());} connection.execute("INSERT INTO research_entries(entry_id,investigation_id,entry_type,body,hypothesis_status,created_at_ms) VALUES(?1,?2,?3,?4,?5,?6)",params![id,investigation_id,request.entry_type,request.body.trim(),request.hypothesis_status,now]).map_err(db_error)?; connection.execute("UPDATE investigations SET updated_at_ms=?2 WHERE investigation_id=?1",params![investigation_id,now]).map_err(db_error)?; Ok(id) })
    }

    pub fn link_investigation_evidence(
        &self,
        investigation_id: &str,
        evidence: &[EvidenceInput],
    ) -> Result<(), String> {
        self.with_connection(|connection| {
            for item in evidence {
                link_evidence(
                    connection,
                    investigation_id,
                    &item.source_type,
                    &item.source_id,
                )?;
            }
            connection
                .execute(
                    "UPDATE investigations SET updated_at_ms=?2 WHERE investigation_id=?1",
                    params![investigation_id, now_ms()],
                )
                .map_err(db_error)?;
            Ok(())
        })
    }

    pub fn list_specimens(&self) -> Result<Vec<CollectionSpecimen>, String> {
        self.with_connection(|connection| { let mut s=connection.prepare("SELECT specimen_id,name,identity_status,notes,classification,investigation_id,created_at_ms,updated_at_ms,(SELECT COUNT(*) FROM specimen_evidence e WHERE e.specimen_id=s.specimen_id) FROM collection_specimens s ORDER BY updated_at_ms DESC").map_err(db_error)?; s.query_map([], specimen_from_row).map_err(db_error)?.map(|r|r.map_err(db_error)).collect() })
    }

    pub fn create_specimen(&self, request: &CreateSpecimenRequest) -> Result<String, String> {
        if request.name.trim().is_empty() || request.name.len() > 160 {
            return Err("specimen name must be between 1 and 160 characters".into());
        }
        if !matches!(
            request.identity_status.as_str(),
            "unidentified" | "tentative"
        ) {
            return Err("specimen identity must be unidentified or tentative".into());
        }
        let id = format!("specimen-{}-{}", now_ms(), unique_suffix());
        let now = now_ms();
        self.with_connection(|connection| { let tx=connection.unchecked_transaction().map_err(db_error)?; if request.evidence.is_empty(){return Err("a specimen needs authentic supporting evidence".into());} tx.execute("INSERT INTO collection_specimens(specimen_id,name,identity_status,notes,classification,investigation_id,created_at_ms,updated_at_ms) VALUES(?1,?2,?3,?4,?5,?6,?7,?7)",params![id,request.name.trim(),request.identity_status,request.notes.as_deref().map(str::trim),request.classification.as_deref().map(str::trim),request.investigation_id,now]).map_err(db_error)?; for item in &request.evidence { link_specimen_evidence(&tx,&id,item)?; } tx.commit().map_err(db_error)?; Ok(id) })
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

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceInput {
    pub source_type: String,
    pub source_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateInvestigationRequest {
    pub title: String,
    pub description: Option<String>,
    pub frequency_hz: Option<i64>,
    pub range_start_hz: Option<i64>,
    pub range_end_hz: Option<i64>,
    pub identity_status: String,
    #[serde(default)]
    pub evidence: Vec<EvidenceInput>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInvestigationRequest {
    pub title: String,
    pub description: Option<String>,
    pub frequency_hz: Option<i64>,
    pub range_start_hz: Option<i64>,
    pub range_end_hz: Option<i64>,
    pub identity_status: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateResearchEntryRequest {
    pub entry_type: String,
    pub body: String,
    pub hypothesis_status: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateExperimentRequest {
    pub template_id: Option<String>,
    pub template_version: Option<i64>,
    pub question: String,
    pub purpose: String,
    pub method: String,
    pub expected_observations: String,
    pub limitations: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default = "empty_json_object")]
    pub planned_settings: serde_json::Value,
    #[serde(default)]
    pub evidence: Vec<EvidenceInput>,
}

fn empty_json_object() -> serde_json::Value {
    serde_json::json!({})
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordExperimentOutcomeRequest {
    pub status: String,
    pub summary: String,
    pub evidence_state: String,
    #[serde(default)]
    pub evidence: Vec<EvidenceInput>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateExperimentComparisonRequest {
    pub baseline: EvidenceInput,
    pub follow_up: EvidenceInput,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveExperimentLearningRequest {
    pub question: String,
    pub interpretation: String,
    pub hypothesis_status: String,
    pub next_investigation: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSpecimenRequest {
    pub name: String,
    pub identity_status: String,
    pub notes: Option<String>,
    pub classification: Option<String>,
    pub investigation_id: Option<String>,
    pub evidence: Vec<EvidenceInput>,
}

fn validate_investigation(request: &CreateInvestigationRequest) -> Result<(), String> {
    if request.title.trim().is_empty() || request.title.len() > 160 {
        return Err("investigation title must be between 1 and 160 characters".into());
    }
    if request.description.as_ref().is_some_and(|v| v.len() > 8000) {
        return Err("investigation description must be at most 8000 characters".into());
    }
    if !matches!(
        request.identity_status.as_str(),
        "unknown" | "tentative" | "identified"
    ) {
        return Err("unsupported investigation identity status".into());
    }
    if let (Some(start), Some(end)) = (request.range_start_hz, request.range_end_hz) {
        if start < 0 || end < start {
            return Err("frequency range is invalid".into());
        }
    }
    Ok(())
}

fn validate_experiment_request(request: &CreateExperimentRequest) -> Result<(), String> {
    if let Some(template_id) = &request.template_id {
        if !matches!(
            template_id.as_str(),
            "repeat-bounded-survey"
                | "overlapping-window-survey"
                | "focused-iq-capture"
                | "laboratory-replay"
                | "before-after-review"
                | "manual"
        ) {
            return Err("unsupported experiment template".into());
        }
        if request.template_version != Some(1) {
            return Err("supported experiment templates require version 1".into());
        }
    } else if request.template_version.is_some() {
        return Err("an experiment template version requires a template".into());
    }
    if !request.planned_settings.is_object() {
        return Err("planned settings must be an object".into());
    }
    validate_planned_settings(request.template_id.as_deref(), &request.planned_settings)?;
    for (label, value, limit) in [
        ("question", &request.question, 2000),
        ("purpose", &request.purpose, 4000),
        ("method", &request.method, 4000),
        (
            "expected observations",
            &request.expected_observations,
            4000,
        ),
        ("limitations", &request.limitations, 4000),
    ] {
        if value.trim().is_empty() || value.len() > limit {
            return Err(format!(
                "experiment {label} must be between 1 and {limit} characters"
            ));
        }
    }
    if request.notes.len() > 4000 {
        return Err("experiment notes must be at most 4000 characters".into());
    }
    Ok(())
}

fn validate_planned_settings(
    template_id: Option<&str>,
    settings: &serde_json::Value,
) -> Result<(), String> {
    let Some(object) = settings.as_object() else {
        return Err("planned settings must be an object".into());
    };
    let allowed: &[&str] = match template_id {
        Some("focused-iq-capture") => &["centerFrequencyHz", "durationSeconds", "sampleRateHz"],
        Some("repeat-bounded-survey") | Some("overlapping-window-survey") => &[
            "startFrequencyHz",
            "endFrequencyHz",
            "dwellSeconds",
            "passes",
            "sampleRateHz",
        ],
        Some("laboratory-replay") | Some("before-after-review") | Some("manual") | None => &[],
        Some(_) => &[],
    };
    if let Some(key) = object.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(format!(
            "planned setting is not supported for this workflow: {key}"
        ));
    }
    for key in object.keys() {
        let value = object
            .get(key)
            .and_then(serde_json::Value::as_u64)
            .ok_or_else(|| format!("planned setting {key} must be a non-negative integer"))?;
        match key.as_str() {
            "durationSeconds" if !matches!(value, 1 | 5 | 10) => {
                return Err("I/Q duration must be 1, 5, or 10 seconds".into());
            }
            "sampleRateHz" if value != 1_024_000 => {
                return Err("only the verified 1.024 MS/s rate is supported".into());
            }
            "passes" if !(1..=4).contains(&value) => {
                return Err("survey passes must be between 1 and 4".into());
            }
            "dwellSeconds" if !(1..=16).contains(&value) => {
                return Err("survey dwell must be between 1 and 16 seconds".into());
            }
            "centerFrequencyHz" if !(1..=6_000_000_000).contains(&value) => {
                return Err("capture center frequency must be between 1 Hz and 6 GHz".into());
            }
            "startFrequencyHz" | "endFrequencyHz" if value == 0 => {
                return Err(format!("planned setting {key} must be greater than zero"));
            }
            _ => {}
        }
    }
    if let (Some(start), Some(end)) = (
        object
            .get("startFrequencyHz")
            .and_then(serde_json::Value::as_u64),
        object
            .get("endFrequencyHz")
            .and_then(serde_json::Value::as_u64),
    ) {
        if end <= start || end - start > 16_000_000 {
            return Err("planned survey range must be increasing and at most 16 MHz".into());
        }
    }
    Ok(())
}

fn validate_outcome_request(request: &RecordExperimentOutcomeRequest) -> Result<(), String> {
    if !matches!(
        request.status.as_str(),
        "in_progress" | "completed" | "inconclusive" | "canceled" | "failed"
    ) {
        return Err("unsupported experiment status".into());
    }
    if request.summary.trim().is_empty() || request.summary.len() > 8000 {
        return Err("experiment outcome must be between 1 and 8000 characters".into());
    }
    if !matches!(
        request.evidence_state.as_str(),
        "none" | "authentic_reference" | "not_verified"
    ) {
        return Err("unsupported experiment evidence state".into());
    }
    Ok(())
}

fn validate_learning_request(request: &SaveExperimentLearningRequest) -> Result<(), String> {
    for (label, value, limit) in [
        ("learning question", &request.question, 2000),
        ("learning interpretation", &request.interpretation, 8000),
        ("next investigation", &request.next_investigation, 4000),
    ] {
        if value.trim().is_empty() || value.len() > limit {
            return Err(format!("{label} must be between 1 and {limit} characters"));
        }
    }
    if !matches!(
        request.hypothesis_status.as_str(),
        "supported" | "weakened" | "unresolved" | "qualified"
    ) {
        return Err("unsupported learning hypothesis status".into());
    }
    Ok(())
}

fn valid_experiment_transition(from: &str, to: &str) -> bool {
    matches!(
        (from, to),
        ("planned", "in_progress" | "canceled")
            | (
                "in_progress",
                "completed" | "inconclusive" | "canceled" | "failed"
            )
    )
}

fn source_is_available(
    connection: &Connection,
    source_type: &str,
    source_id: &str,
) -> Result<bool, String> {
    Ok(match source_type {
        "journal_session" => connection.query_row("SELECT COUNT(*) FROM sessions WHERE run_id=?1", params![source_id], |r| r.get::<_, i64>(0)).map_err(db_error)? == 1,
        "observation" => connection.query_row("SELECT COUNT(*) FROM observations WHERE observation_id=?1 AND source_kind='rtl_433_live'", params![source_id], |r| r.get::<_, i64>(0)).map_err(db_error)? == 1,
        "lab_capture" => connection.query_row("SELECT COUNT(*) FROM lab_captures WHERE capture_id=?1 AND source_kind!='generated_synthetic_fixture' AND integrity='verified_at_import'", params![source_id], |r| r.get::<_, i64>(0)).map_err(db_error)? == 1,
        "survey_candidate" => connection.query_row("SELECT COUNT(*) FROM survey_candidates c JOIN sessions s ON s.run_id=c.run_id WHERE c.candidate_id=?1 AND s.source_kind='rf_survey_live'", params![source_id], |r| r.get::<_, i64>(0)).map_err(db_error)? == 1,
        _ => false,
    })
}

fn source_is_output_available(
    connection: &Connection,
    source_type: &str,
    source_id: &str,
) -> Result<bool, String> {
    Ok(match source_type {
        "lab_capture" => source_is_available(connection, source_type, source_id)?,
        "survey_candidate" => connection.query_row("SELECT COUNT(*) FROM survey_candidates c JOIN sessions s ON s.run_id=c.run_id WHERE c.candidate_id=?1 AND s.source_kind='rf_survey_live' AND s.outcome='ended'", params![source_id], |r| r.get::<_, i64>(0)).map_err(db_error)? == 1,
        "journal_session" => connection.query_row("SELECT COUNT(*) FROM sessions WHERE run_id=?1 AND outcome='ended'", params![source_id], |r| r.get::<_, i64>(0)).map_err(db_error)? == 1,
        "observation" => connection.query_row("SELECT COUNT(*) FROM observations o JOIN sessions s ON s.run_id=o.session_id WHERE o.observation_id=?1 AND o.source_kind='rtl_433_live' AND s.outcome='ended'", params![source_id], |r| r.get::<_, i64>(0)).map_err(db_error)? == 1,
        _ => false,
    })
}

fn link_experiment_evidence(
    transaction: &Transaction<'_>,
    experiment_id: &str,
    item: &EvidenceInput,
    role: &str,
) -> Result<(), String> {
    if !matches!(
        role,
        "motivation" | "input" | "output" | "comparison" | "limitation"
    ) {
        return Err("unsupported experiment evidence role".into());
    }
    let eligible = if role == "output" {
        source_is_output_available(transaction, &item.source_type, &item.source_id)?
    } else {
        source_is_available(transaction, &item.source_type, &item.source_id)?
    };
    if !eligible {
        return Err(format!(
            "authentic evidence {}:{} was not found or is not eligible",
            item.source_type, item.source_id
        ));
    }
    if role == "output" {
        let already_linked: i64 = transaction
            .query_row(
                "SELECT COUNT(*) FROM experiment_evidence WHERE experiment_id=?1 AND source_type=?2 AND source_id=?3",
                params![experiment_id, item.source_type, item.source_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if already_linked != 0 {
            return Err(format!(
                "output evidence {}:{} is already attached or was used as motivation",
                item.source_type, item.source_id
            ));
        }
    }
    transaction.execute("INSERT OR IGNORE INTO experiment_evidence(experiment_id,role,source_type,source_id) VALUES(?1,?2,?3,?4)", params![experiment_id, role, item.source_type, item.source_id]).map_err(db_error)?;
    Ok(())
}

fn link_evidence(
    connection: &Connection,
    investigation_id: &str,
    source_type: &str,
    source_id: &str,
) -> Result<(), String> {
    let valid = match source_type {
        "journal_session" => connection.query_row("SELECT COUNT(*) FROM sessions WHERE run_id=?1",params![source_id],|r|r.get::<_,i64>(0)).map_err(db_error)? == 1,
        "observation" => connection.query_row("SELECT COUNT(*) FROM observations WHERE observation_id=?1 AND source_kind='rtl_433_live'",params![source_id],|r|r.get::<_,i64>(0)).map_err(db_error)? == 1,
        "lab_capture" => connection.query_row("SELECT COUNT(*) FROM lab_captures WHERE capture_id=?1 AND source_kind!='generated_synthetic_fixture' AND integrity='verified_at_import'",params![source_id],|r|r.get::<_,i64>(0)).map_err(db_error)? == 1,
        "survey_candidate" => connection.query_row("SELECT COUNT(*) FROM survey_candidates c JOIN sessions s ON s.run_id=c.run_id WHERE c.candidate_id=?1 AND s.source_kind='rf_survey_live'",params![source_id],|r|r.get::<_,i64>(0)).map_err(db_error)? == 1,
        _ => false,
    };
    if !valid {
        return Err(format!(
            "authentic evidence {source_type}:{source_id} was not found or is not eligible"
        ));
    }
    connection.execute("INSERT OR IGNORE INTO investigation_evidence(investigation_id,source_type,source_id,linked_at_ms) VALUES(?1,?2,?3,?4)",params![investigation_id,source_type,source_id,now_ms()]).map_err(db_error)?;
    Ok(())
}

fn link_specimen_evidence(
    transaction: &Transaction<'_>,
    specimen_id: &str,
    item: &EvidenceInput,
) -> Result<(), String> {
    let valid = match item.source_type.as_str() {
        "journal_session" => transaction.query_row("SELECT COUNT(*) FROM sessions WHERE run_id=?1",params![item.source_id],|r|r.get::<_,i64>(0)).map_err(db_error)? == 1,
        "lab_capture" => transaction.query_row("SELECT COUNT(*) FROM lab_captures WHERE capture_id=?1 AND source_kind!='generated_synthetic_fixture' AND integrity='verified_at_import'",params![item.source_id],|r|r.get::<_,i64>(0)).map_err(db_error)? == 1,
        "survey_candidate" => transaction.query_row("SELECT COUNT(*) FROM survey_candidates c JOIN sessions s ON s.run_id=c.run_id WHERE c.candidate_id=?1 AND s.source_kind='rf_survey_live'",params![item.source_id],|r|r.get::<_,i64>(0)).map_err(db_error)? == 1,
        "observation" => transaction.query_row("SELECT COUNT(*) FROM observations WHERE observation_id=?1 AND source_kind='rtl_433_live'",params![item.source_id],|r|r.get::<_,i64>(0)).map_err(db_error)? == 1,
        _ => false,
    };
    if !valid {
        return Err(format!(
            "authentic evidence {}:{} is not eligible for Collection",
            item.source_type, item.source_id
        ));
    }
    transaction.execute("INSERT OR IGNORE INTO specimen_evidence(specimen_id,source_type,source_id) VALUES(?1,?2,?3)",params![specimen_id,item.source_type,item.source_id]).map_err(db_error)?;
    Ok(())
}

fn load_evidence(
    connection: &Connection,
    source_type: &str,
    source_id: &str,
) -> Result<EvidenceReference, String> {
    let result = match source_type {
        "journal_session" => connection.query_row("SELECT source_kind,created_at_ms,configured_frequency_hz,effective_plan_json,outcome FROM sessions WHERE run_id=?1",params![source_id],|r| Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?,r.get::<_,String>(3)?,r.get::<_,Option<String>>(4)?))).optional().map_err(db_error)?.map(|(kind,at,freq,plan,outcome)| { let value:serde_json::Value=serde_json::from_str(&plan).unwrap_or_default(); let survey = kind == "rf_survey_live"; let completed_windows = if survey { connection.query_row("SELECT COUNT(*) FROM survey_windows WHERE run_id=?1 AND status='completed'", params![source_id], |r| r.get::<_, i64>(0)).ok().map(|v| v as usize) } else { None }; let candidate_count = if survey { connection.query_row("SELECT COUNT(*) FROM survey_candidates WHERE run_id=?1", params![source_id], |r| r.get::<_, i64>(0)).ok().map(|v| v as usize) } else { None }; EvidenceReference { source_type:source_type.into(),source_id:source_id.into(),title:format!("{} session {source_id}",kind.replace('_'," ")),recorded_at_ms:Some(at),frequency_hz:Some(freq as f64),range_start_hz:value.get("startFrequencyHz").and_then(serde_json::Value::as_i64),range_end_hz:value.get("endFrequencyHz").and_then(serde_json::Value::as_i64),summary:format!("Outcome: {}",outcome.clone().unwrap_or_else(||"in progress".into())),quality:kind,available:true,journal_run_id:Some(source_id.into()),survey_run_id:if survey { Some(source_id.into()) } else { None },session_outcome:outcome,survey_passes:value.get("passes").and_then(serde_json::Value::as_u64).map(|v|v as usize),survey_completed_windows:completed_windows,survey_candidate_count:candidate_count,observed_pass_count:None,prominence_db:None,capture_datatype:None,capture_sample_rate_hz:None,capture_duration_seconds:None} }),
        "lab_capture" => connection.query_row("SELECT title,imported_at_ms,center_frequency_hz,integrity,source_kind,datatype,sample_rate_hz,duration_seconds FROM lab_captures WHERE capture_id=?1",params![source_id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,Option<f64>>(2)?,r.get::<_,String>(3)?,r.get::<_,String>(4)?,r.get::<_,String>(5)?,r.get::<_,f64>(6)?,r.get::<_,f64>(7)?))).optional().map_err(db_error)?.map(|(title,at,freq,integrity,kind,datatype,sample_rate,duration)|EvidenceReference{source_type:source_type.into(),source_id:source_id.into(),title,recorded_at_ms:Some(at),frequency_hz:freq,range_start_hz:None,range_end_hz:None,summary:format!("{kind}; {integrity}"),quality:integrity.clone(),available:kind!="generated_synthetic_fixture"&&integrity=="verified_at_import",journal_run_id:None,survey_run_id:None,session_outcome:None,survey_passes:None,survey_completed_windows:None,survey_candidate_count:None,observed_pass_count:None,prominence_db:None,capture_datatype:Some(datatype),capture_sample_rate_hz:Some(sample_rate),capture_duration_seconds:Some(duration)}),
        "observation" => connection.query_row("SELECT model,receipt_timestamp_ms,configured_frequency_hz,source_kind,session_id FROM observations WHERE observation_id=?1",params![source_id],|r|Ok((r.get::<_,Option<String>>(0)?,r.get::<_,i64>(1)?,r.get::<_,Option<i64>>(2)?,r.get::<_,String>(3)?,r.get::<_,String>(4)?))).optional().map_err(db_error)?.map(|(model,at,freq,kind,session_id)|EvidenceReference{source_type:source_type.into(),source_id:source_id.into(),title:model.unwrap_or_else(||"rtl_433 observation".into()),recorded_at_ms:Some(at),frequency_hz:freq.map(|v|v as f64),range_start_hz:None,range_end_hz:None,summary:"Decoded JSON observation; protocol fields are not identity proof.".into(),quality:kind,available:true,journal_run_id:Some(session_id),survey_run_id:None,session_outcome:None,survey_passes:None,survey_completed_windows:None,survey_candidate_count:None,observed_pass_count:None,prominence_db:None,capture_datatype:None,capture_sample_rate_hz:None,capture_duration_seconds:None}),
        "survey_candidate" => connection.query_row("SELECT c.run_id,c.center_frequency_hz,c.region_start_hz,c.region_end_hz,s.created_at_ms,c.prominence_db,c.observed_passes_json,s.outcome FROM survey_candidates c JOIN sessions s ON s.run_id=c.run_id WHERE c.candidate_id=?1",params![source_id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?,r.get::<_,i64>(3)?,r.get::<_,i64>(4)?,r.get::<_,f64>(5)?,r.get::<_,String>(6)?,r.get::<_,Option<String>>(7)?))).optional().map_err(db_error)?.map(|(run_id,center,start,end,at,prominence,observed_passes_json,outcome)|EvidenceReference{source_type:source_type.into(),source_id:source_id.into(),title:format!("Measured candidate near {:.6} MHz",center as f64/1_000_000.0),recorded_at_ms:Some(at),frequency_hz:Some(center as f64),range_start_hz:Some(start),range_end_hz:Some(end),summary:format!("Relative prominence {prominence:.1} dB; uncalibrated survey evidence."),quality:"rf_survey_live".into(),available:true,journal_run_id:Some(run_id.clone()),survey_run_id:Some(run_id),session_outcome:outcome,survey_passes:None,survey_completed_windows:None,survey_candidate_count:Some(1),observed_pass_count:serde_json::from_str::<Vec<usize>>(&observed_passes_json).ok().map(|passes|passes.len()),prominence_db:Some(prominence),capture_datatype:None,capture_sample_rate_hz:None,capture_duration_seconds:None}),
        _ => None,
    };
    Ok(result.unwrap_or(EvidenceReference {
        source_type: source_type.into(),
        source_id: source_id.into(),
        title: "Unavailable evidence".into(),
        recorded_at_ms: None,
        frequency_hz: None,
        range_start_hz: None,
        range_end_hz: None,
        summary: "The original record is unavailable; no replacement was created.".into(),
        quality: "unavailable".into(),
        available: false,
        journal_run_id: None,
        survey_run_id: None,
        session_outcome: None,
        survey_passes: None,
        survey_completed_windows: None,
        survey_candidate_count: None,
        observed_pass_count: None,
        prominence_db: None,
        capture_datatype: None,
        capture_sample_rate_hz: None,
        capture_duration_seconds: None,
    }))
}

const COMPARISON_ALGORITHM: &str = "rf-pokedex-evidence-comparison-1";

fn format_number(value: Option<f64>, unit: &str) -> String {
    value.map_or_else(|| "unknown".into(), |value| format!("{value:.6} {unit}"))
}

fn compare_evidence(
    connection: &Connection,
    experiment_id: &str,
    request: &CreateExperimentComparisonRequest,
) -> Result<ExperimentComparison, String> {
    if request.baseline.source_type == request.follow_up.source_type
        && request.baseline.source_id == request.follow_up.source_id
    {
        return Err("baseline and follow-up must be different evidence records".into());
    }
    let baseline = load_evidence(
        connection,
        &request.baseline.source_type,
        &request.baseline.source_id,
    )?;
    let follow_up = load_evidence(
        connection,
        &request.follow_up.source_type,
        &request.follow_up.source_id,
    )?;
    if !baseline.available || !follow_up.available {
        return Err("comparisons require two available authentic evidence records".into());
    }
    let mut values = Vec::new();
    let mut limitations = vec!["Different records may represent different physical sources; this comparison does not establish shared transmitter identity.".into()];
    let mut recommendations = Vec::new();

    let mut add_numeric = |property: &str,
                           label: &str,
                           baseline_value: Option<f64>,
                           follow_value: Option<f64>,
                           unit: &str,
                           interpretation: &str| {
        let comparable = baseline_value.is_some() && follow_value.is_some();
        values.push(ComparisonValue {
            property: property.into(),
            label: label.into(),
            baseline: format_number(baseline_value, unit),
            follow_up: format_number(follow_value, unit),
            difference: baseline_value
                .zip(follow_value)
                .map(|(left, right)| right - left),
            unit: Some(unit.into()),
            interpretation: if comparable {
                interpretation.into()
            } else {
                format!(
                    "{label} cannot be quantified because one or both records do not report it."
                )
            },
            comparable,
        });
    };
    add_numeric(
        "center_frequency_hz",
        "Center frequency",
        baseline.frequency_hz,
        follow_up.frequency_hz,
        "Hz",
        "This is a metadata change between the selected records, not evidence of a changed transmitter.",
    );

    if baseline.source_type == "lab_capture" && follow_up.source_type == "lab_capture" {
        add_numeric(
            "sample_rate_hz",
            "Sample rate",
            baseline.capture_sample_rate_hz,
            follow_up.capture_sample_rate_hz,
            "Hz",
            "Sample-rate metadata is comparable, but a rate difference qualifies direct spectral comparisons.",
        );
        add_numeric(
            "duration_seconds",
            "Recording duration",
            baseline.capture_duration_seconds,
            follow_up.capture_duration_seconds,
            "s",
            "Recording duration is comparable metadata; it does not measure transmission persistence outside the recorded windows.",
        );
        if baseline.capture_datatype != follow_up.capture_datatype {
            limitations.push(format!("Sample datatype differs ({} vs {}); raw-sample amplitudes and derived spectra should not be treated as directly equivalent.", baseline.capture_datatype.as_deref().unwrap_or("unknown"), follow_up.capture_datatype.as_deref().unwrap_or("unknown")));
        }
        if baseline.capture_sample_rate_hz != follow_up.capture_sample_rate_hz {
            limitations.push(
                "Sample rates differ; no direct spectral-level difference was calculated.".into(),
            );
            recommendations.push("Repeat the follow-up with the baseline sample rate and the same reviewed analysis settings.".into());
        }
        limitations.push("Stored Laboratory records contain capture metadata, not a durable selected FFT result; no spectral peak or level difference was invented.".into());
        limitations.push("Receiver identity, gain, FFT window and analysis settings are not stored on the evidence reference; spectral-level interpretation remains unresolved.".into());
    } else if baseline.source_type == "survey_candidate"
        && follow_up.source_type == "survey_candidate"
    {
        add_numeric(
            "relative_prominence_db",
            "Relative spectral prominence",
            baseline.prominence_db,
            follow_up.prominence_db,
            "dB relative",
            "This compares the detector's relative prominence values only; it is not calibrated received power or SNR.",
        );
        limitations.push("Relative FFT prominence is detector-relative and uncalibrated; it must not be read as received power or SNR.".into());
        limitations.push("The stored evidence does not establish identical receiver, gain, window, FFT, or detector settings across survey runs.".into());
        recommendations.push("Repeat the survey with documented, matching acquisition and detector settings before interpreting a prominence change.".into());
    } else {
        limitations.push("The selected evidence types expose different measurement definitions, so no shared numeric measurement was calculated.".into());
        recommendations.push("Select two records of the same measurement type with complete provenance and reviewed processing settings.".into());
    }
    for evidence in [&baseline, &follow_up] {
        let quality = format!("{} {}", evidence.quality, evidence.summary).to_ascii_lowercase();
        if [
            "saturat", "clipp", "invalid", "missing", "partial", "failed", "stopped",
        ]
        .iter()
        .any(|term| quality.contains(term))
        {
            limitations.push(format!(
                "{} reports a quality limitation: {}",
                evidence.title, evidence.summary
            ));
            recommendations.push("Investigate saturation, clipping, missing samples, or partial coverage before relying on the affected difference.".into());
        }
    }
    if values.iter().all(|value| !value.comparable) {
        recommendations.push("Acquire or process evidence with the missing measurement metadata so the proposed question can be tested.".into());
    }
    let material_limitation = baseline.source_type != follow_up.source_type
        || limitations.iter().any(|item| {
            item.starts_with("Sample datatype differs")
                || item.starts_with("Sample rates differ")
                || item.contains("does not establish identical")
                || item.contains("quality limitation")
        });
    let assessment = if values.iter().any(|value| value.comparable) && material_limitation {
        "limited"
    } else if values.iter().any(|value| value.comparable) {
        "comparable"
    } else if baseline.available && follow_up.available {
        "insufficient_information"
    } else {
        "not_comparable"
    };
    Ok(ExperimentComparison {
        comparison_id: format!("comparison-{}-{}", now_ms(), unique_suffix()),
        experiment_id: experiment_id.into(),
        baseline: ExperimentEvidence {
            role: "baseline".into(),
            source_type: request.baseline.source_type.clone(),
            source_id: request.baseline.source_id.clone(),
            available: true,
        },
        follow_up: ExperimentEvidence {
            role: "follow_up".into(),
            source_type: request.follow_up.source_type.clone(),
            source_id: request.follow_up.source_id.clone(),
            available: true,
        },
        assessment: assessment.into(),
        values,
        limitations: limitations
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect(),
        recommendations: recommendations
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect(),
        algorithm_version: COMPARISON_ALGORITHM.into(),
        created_at_ms: now_ms(),
        learning: None,
    })
}

fn summary_citation(evidence: &EvidenceReference, field: Option<&str>) -> ResearchSummaryCitation {
    ResearchSummaryCitation {
        source_type: evidence.source_type.clone(),
        source_id: evidence.source_id.clone(),
        source_title: evidence.title.clone(),
        available: evidence.available,
        field: field.map(str::to_owned),
    }
}

fn summary_item(
    item_id: &str,
    title: &str,
    statement: String,
    citations: Vec<ResearchSummaryCitation>,
    fields: &[&str],
    rule_id: Option<&str>,
    reason: Option<&str>,
) -> ResearchSummaryItem {
    summary_item_with_values(
        item_id,
        title,
        statement,
        citations,
        fields,
        Vec::new(),
        rule_id,
        reason,
    )
}

fn summary_item_with_values(
    item_id: &str,
    title: &str,
    statement: String,
    citations: Vec<ResearchSummaryCitation>,
    fields: &[&str],
    values: Vec<ResearchSummaryValue>,
    rule_id: Option<&str>,
    reason: Option<&str>,
) -> ResearchSummaryItem {
    ResearchSummaryItem {
        item_id: item_id.into(),
        title: title.into(),
        statement,
        citations,
        fields: fields.iter().map(|field| (*field).into()).collect(),
        values,
        rule_id: rule_id.map(str::to_owned),
        reason: reason.map(str::to_owned),
    }
}

fn frequency_label(frequency_hz: f64) -> String {
    format!("{:.6} MHz", frequency_hz / 1_000_000.0)
}

fn range_label(start_hz: i64, end_hz: i64) -> String {
    format!(
        "{:.6}–{:.6} MHz",
        start_hz as f64 / 1_000_000.0,
        end_hz as f64 / 1_000_000.0
    )
}

fn build_research_summary(evidence: &[EvidenceReference]) -> ResearchSummary {
    let available: Vec<&EvidenceReference> =
        evidence.iter().filter(|item| item.available).collect();
    let unavailable: Vec<&EvidenceReference> =
        evidence.iter().filter(|item| !item.available).collect();
    let mut measured_facts = Vec::new();
    let mut interpretations = Vec::new();
    let mut unknowns = Vec::new();
    let mut conflicts = Vec::new();
    let mut recommendations = Vec::new();

    for item in &available {
        if item.source_type == "journal_session" && item.quality == "rf_survey_live" {
            let outcome = item.session_outcome.as_deref().unwrap_or("in progress");
            let windows = item
                .survey_completed_windows
                .map(|value| value.to_string())
                .unwrap_or_else(|| "unknown".into());
            let candidates = item
                .survey_candidate_count
                .map(|value| value.to_string())
                .unwrap_or_else(|| "unknown".into());
            measured_facts.push(summary_item_with_values(
                &format!("survey-session:{}", item.source_id),
                "Bounded survey coverage",
                format!(
                    "A bounded survey session ended with outcome {outcome}; {windows} completed sampled windows and {candidates} stored candidate regions were reported."
                ),
                vec![summary_citation(item, Some("survey coverage and outcome"))],
                &["sessionOutcome", "surveyCompletedWindows", "surveyCandidateCount"],
                [
                    item.survey_completed_windows.map(|value| ResearchSummaryValue {
                        field: "surveyCompletedWindows".into(),
                        value: value.to_string(),
                        unit: Some("completed windows".into()),
                    }),
                    item.survey_candidate_count.map(|value| ResearchSummaryValue {
                        field: "surveyCandidateCount".into(),
                        value: value.to_string(),
                        unit: Some("candidate regions".into()),
                    }),
                ]
                .into_iter()
                .flatten()
                .collect(),
                None,
                None,
            ));
            if outcome != "completed" {
                unknowns.push(summary_item(
                    &format!("limited-session:{}", item.source_id),
                    "Survey coverage is limited",
                    format!(
                        "This survey was {outcome}, so its sampled windows and gaps cannot support a complete statement about the requested range."
                    ),
                    vec![summary_citation(item, Some("sessionOutcome"))],
                    &["sessionOutcome", "surveyCompletedWindows"],
                    None,
                    Some("low_quality_or_limited"),
                ));
            }
        }

        if item.source_type == "survey_candidate" {
            let region = match (item.range_start_hz, item.range_end_hz) {
                (Some(start), Some(end)) => range_label(start, end),
                _ => "an unknown frequency region".into(),
            };
            let mut statement = format!(
                "A bounded survey stored measured activity near {} in {}.",
                item.frequency_hz
                    .map(frequency_label)
                    .unwrap_or_else(|| "an unknown frequency".into()),
                region
            );
            let mut fields = vec!["frequencyHz", "rangeStartHz", "rangeEndHz"];
            if let Some(prominence) = item.prominence_db {
                statement.push_str(&format!(
                    " The detector recorded {:.1} dB relative prominence.",
                    prominence
                ));
                fields.push("prominenceDb");
            }
            let mut values = Vec::new();
            if let Some(frequency) = item.frequency_hz {
                values.push(ResearchSummaryValue {
                    field: "frequencyHz".into(),
                    value: frequency.to_string(),
                    unit: Some("Hz".into()),
                });
            }
            if let (Some(start), Some(end)) = (item.range_start_hz, item.range_end_hz) {
                values.push(ResearchSummaryValue {
                    field: "rangeStartHz/rangeEndHz".into(),
                    value: format!("{start}–{end}"),
                    unit: Some("Hz".into()),
                });
            }
            if let Some(prominence) = item.prominence_db {
                values.push(ResearchSummaryValue {
                    field: "prominenceDb".into(),
                    value: format!("{prominence:.1}"),
                    unit: Some("relative dB".into()),
                });
            }
            measured_facts.push(summary_item_with_values(
                &format!("candidate:{}", item.source_id),
                "Measured survey candidate",
                statement,
                vec![summary_citation(
                    item,
                    Some("candidate frequency and detector fields"),
                )],
                &fields,
                values,
                None,
                None,
            ));
            if item.prominence_db.is_none() {
                unknowns.push(summary_item(
                    &format!("missing-prominence:{}", item.source_id),
                    "Candidate prominence is unavailable",
                    "The linked candidate has no stored relative prominence value, so its detector strength cannot be summarized here.".into(),
                    vec![summary_citation(item, Some("prominenceDb"))],
                    &["prominenceDb"],
                    None,
                    Some("missing_field"),
                ));
            }
            if item.frequency_hz.is_none()
                || item.range_start_hz.is_none()
                || item.range_end_hz.is_none()
            {
                unknowns.push(summary_item(
                    &format!("missing-frequency-region:{}", item.source_id),
                    "Candidate frequency metadata is incomplete",
                    "The linked candidate does not contain a complete frequency and region description, so the measured location cannot be stated precisely.".into(),
                    vec![summary_citation(item, Some("frequencyHz/rangeStartHz/rangeEndHz"))],
                    &["frequencyHz", "rangeStartHz", "rangeEndHz"],
                    None,
                    Some("missing_field"),
                ));
            }
        }

        if item.source_type == "observation" {
            measured_facts.push(summary_item_with_values(
                &format!("observation:{}", item.source_id),
                "Saved decoder observation",
                format!(
                    "A live decoder observation is linked as {} at {}.",
                    item.title,
                    item.recorded_at_ms
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "an unknown time".into())
                ),
                vec![summary_citation(item, Some("decoder observation record"))],
                &["title", "recordedAtMs", "quality"],
                item.recorded_at_ms
                    .map(|value| {
                        vec![ResearchSummaryValue {
                            field: "recordedAtMs".into(),
                            value: value.to_string(),
                            unit: Some("Unix milliseconds".into()),
                        }]
                    })
                    .unwrap_or_default(),
                None,
                None,
            ));
        }
    }

    let mut capture_groups: BTreeMap<String, Vec<&EvidenceReference>> = BTreeMap::new();
    for item in available
        .iter()
        .copied()
        .filter(|item| item.source_type == "lab_capture")
    {
        let key = format!(
            "{:?}|{:?}|{:?}",
            item.capture_datatype, item.capture_sample_rate_hz, item.capture_duration_seconds
        );
        capture_groups.entry(key).or_default().push(item);
    }
    for (group_index, captures) in capture_groups.values().enumerate() {
        let first = captures[0];
        let statement = match (
            first.capture_datatype.as_deref(),
            first.capture_sample_rate_hz,
            first.capture_duration_seconds,
        ) {
            (Some(datatype), Some(rate), Some(duration)) => format!(
                "{} verified I/Q capture{} record {datatype} samples at {rate:.0} samples/s for {duration:.3} s.",
                captures.len(),
                if captures.len() == 1 { "" } else { "s" }
            ),
            _ => "A verified I/Q capture is linked, but its format, sample rate, or duration metadata is unavailable.".into(),
        };
        let citations = captures
            .iter()
            .map(|capture| summary_citation(capture, Some("capture format and duration metadata")))
            .collect();
        let mut values = Vec::new();
        if let Some(datatype) = first.capture_datatype.as_deref() {
            values.push(ResearchSummaryValue {
                field: "captureDatatype".into(),
                value: datatype.into(),
                unit: Some("sample format".into()),
            });
        }
        if let Some(rate) = first.capture_sample_rate_hz {
            values.push(ResearchSummaryValue {
                field: "captureSampleRateHz".into(),
                value: format!("{rate:.0}"),
                unit: Some("samples/s".into()),
            });
        }
        if let Some(duration) = first.capture_duration_seconds {
            values.push(ResearchSummaryValue {
                field: "captureDurationSeconds".into(),
                value: format!("{duration:.3}"),
                unit: Some("s".into()),
            });
        }
        measured_facts.push(summary_item_with_values(
            &format!("capture-group:{group_index}"),
            "Verified I/Q capture metadata",
            statement,
            citations,
            &[
                "captureDatatype",
                "captureSampleRateHz",
                "captureDurationSeconds",
                "quality",
            ],
            values,
            None,
            None,
        ));
        if first.capture_datatype.is_none()
            || first.capture_sample_rate_hz.is_none()
            || first.capture_duration_seconds.is_none()
        {
            unknowns.push(summary_item(
                &format!("missing-capture-metadata:{group_index}"),
                "Capture metadata is incomplete",
                "The linked verified capture is available, but its format, sample rate, or duration metadata is incomplete for a precise summary.".into(),
                captures
                    .iter()
                    .map(|capture| summary_citation(capture, Some("capture format and duration metadata")))
                    .collect(),
                &["captureDatatype", "captureSampleRateHz", "captureDurationSeconds"],
                None,
                Some("missing_field"),
            ));
        }
    }

    let candidates: Vec<&EvidenceReference> = available
        .iter()
        .copied()
        .filter(|item| item.source_type == "survey_candidate")
        .collect();
    if !candidates.is_empty() {
        let recurring: Vec<&EvidenceReference> = candidates
            .iter()
            .copied()
            .filter(|item| item.observed_pass_count.is_some_and(|count| count > 1))
            .collect();
        if !recurring.is_empty() {
            let pass_count = recurring
                .iter()
                .filter_map(|item| item.observed_pass_count)
                .max()
                .unwrap_or(0);
            let citations = recurring
                .iter()
                .map(|item| summary_citation(item, Some("observedPasses")))
                .collect();
            interpretations.push(summary_item(
                "survey-recurrence",
                "Recurrence within observed visits",
                format!(
                    "Some linked candidates were observed in as many as {pass_count} recorded survey passes. This makes the activity worth revisiting within comparable coverage; it does not establish continuous transmission or a shared physical source."
                ),
                citations,
                &["observedPasses"],
                Some("survey-repetition"),
                None,
            ));
        }
        interpretations.push(summary_item(
            "relative-prominence",
            "Relative prominence is not calibrated power",
            "The linked survey prominence values are local detector comparisons, not calibrated power or SNR.".into(),
            candidates
                .iter()
                .map(|item| summary_citation(item, Some("prominenceDb")))
                .collect(),
            &["prominenceDb"],
            Some("energy-relative"),
            None,
        ));
        let citations = candidates
            .iter()
            .map(|item| summary_citation(item, Some("candidate frequency and coverage")))
            .collect();
        recommendations.push(ResearchSummaryRecommendation {
            recommendation_id: "focused-iq-capture".into(),
            title: "Preserve a focused sample".to_string(),
            question: "Does a deliberate recording preserve a repeatable feature for Laboratory inspection?".into(),
            statement: "Use the existing bounded I/Q capture flow around a selected candidate, then inspect the authentic recording in Laboratory. This can preserve evidence for closer analysis but cannot establish modulation or identity.".into(),
            destination: "Explore → I/Q Capture → Laboratory".into(),
            citations,
        });
        recommendations.push(ResearchSummaryRecommendation {
            recommendation_id: "repeat-bounded-survey".into(),
            title: "Repeat comparable survey coverage".to_string(),
            question: "Does the activity recur in another bounded visit with recorded coverage?".into(),
            statement: "Repeat the same bounded range and passes, then compare actual windows, gaps, and candidates. A changed or empty result remains bounded evidence.".into(),
            destination: "Explore → Discovery Survey".into(),
            citations: candidates
                .iter()
                .map(|item| summary_citation(item, Some("survey candidate and observed passes")))
                .collect(),
        });
    }

    if !capture_groups.is_empty() {
        let captures: Vec<&EvidenceReference> = available
            .iter()
            .copied()
            .filter(|item| item.source_type == "lab_capture")
            .collect();
        interpretations.push(summary_item(
            "capture-replay",
            "A capture preserves samples, not an interpretation",
            "Verified I/Q samples can support a repeatable Laboratory replay or measurement, but the capture metadata alone does not establish protocol, modulation, station, or physical identity.".into(),
            captures
                .iter()
                .map(|item| summary_citation(item, Some("quality and capture metadata")))
                .collect(),
            &["quality", "captureDatatype", "captureSampleRateHz", "captureDurationSeconds"],
            Some("capture-quality"),
            None,
        ));
        recommendations.push(ResearchSummaryRecommendation {
            recommendation_id: "laboratory-replay".into(),
            title: "Inspect another Laboratory window".to_string(),
            question: "Does the measured feature recur in another time window or analysis setting of the same recording?".into(),
            statement: "Replay the verified capture in Laboratory with a deliberate time window or validated FFT setting and record the measured result separately.".into(),
            destination: "Laboratory".into(),
            citations: captures
                .iter()
                .map(|item| summary_citation(item, Some("captureId")))
                .collect(),
        });
    }

    if available
        .iter()
        .all(|item| item.source_type != "observation")
        && !available.is_empty()
    {
        unknowns.push(summary_item(
            "protocol-unknown",
            "Protocol remains unknown",
            "No linked live decoder observation is available in this investigation. The absence of a linked decode does not establish that no protocol or transmission exists.".into(),
            available
                .iter()
                .map(|item| summary_citation(item, Some("available linked evidence")))
                .collect(),
            &["sourceType", "sourceId"],
            Some("decode-boundary"),
            Some("unresolved"),
        ));
    }

    if !available.is_empty() {
        unknowns.push(summary_item(
            "identity-unknown",
            "Physical identity remains unknown",
            "The linked measurements do not establish a station, device, modulation, location, or unique physical transmitter. Measurements from different times or sessions are not assumed to share a source.".into(),
            available
                .iter()
                .map(|item| summary_citation(item, Some("linked evidence")))
                .collect(),
            &["recordedAtMs", "sourceType", "sourceId"],
            None,
            Some("unsupported_identity_inference"),
        ));
    }

    for item in &unavailable {
        unknowns.push(summary_item(
            &format!("unavailable:{}:{}", item.source_type, item.source_id),
            "Linked source is unavailable",
            format!(
                "The linked {} record {} is unavailable; no replacement evidence was created.",
                item.source_type, item.source_id
            ),
            vec![summary_citation(item, None)],
            &["sourceType", "sourceId"],
            None,
            Some("unavailable_source"),
        ));
    }

    for item in evidence.iter().filter(|item| item.available) {
        if let (Some(start), Some(end)) = (item.range_start_hz, item.range_end_hz) {
            if start > end {
                conflicts.push(ResearchSummaryConflict {
                    conflict_id: format!("range:{}", item.source_id),
                    field: "rangeStartHz/rangeEndHz".into(),
                    statement: format!(
                        "The linked source reports a range beginning at {start} Hz after its reported end at {end} Hz; the range cannot be interpreted without correction."
                    ),
                    citations: vec![summary_citation(item, Some("rangeStartHz/rangeEndHz"))],
                });
            }
            if let Some(frequency) = item.frequency_hz {
                if frequency < start as f64 || frequency > end as f64 {
                    conflicts.push(ResearchSummaryConflict {
                        conflict_id: format!("frequency-range:{}", item.source_id),
                        field: "frequencyHz/range".into(),
                        statement: format!(
                            "The linked source reports {} outside its stored range {}. The application does not choose which field is correct.",
                            frequency_label(frequency),
                            range_label(start, end)
                        ),
                        citations: vec![summary_citation(item, Some("frequencyHz/range"))],
                    });
                }
            }
        }
        if let (Some(observed), Some(total)) = (item.observed_pass_count, item.survey_passes) {
            if observed > total {
                conflicts.push(ResearchSummaryConflict {
                    conflict_id: format!("passes:{}", item.source_id),
                    field: "observedPassCount/surveyPasses".into(),
                    statement: format!(
                        "The linked source reports observation in {observed} passes but only {total} total passes; the application does not reconcile those values."
                    ),
                    citations: vec![summary_citation(item, Some("observedPassCount/surveyPasses"))],
                });
            }
        }
    }

    if !candidates.is_empty() {
        interpretations.push(summary_item(
            "tuner-artifacts",
            "Window position needs skepticism",
            "A candidate's bounded frequency region may be affected by center/DC behavior, edge attenuation, gain changes, or local interference. An overlapping retune can test whether the measured feature moves with the receiver window.".into(),
            candidates
                .iter()
                .map(|item| summary_citation(item, Some("frequency region and detector limitations")))
                .collect(),
            &["rangeStartHz", "rangeEndHz", "limitations"],
            Some("tuner-artifacts"),
            None,
        ));
    }

    ResearchSummary {
        summary_version: "research-summary-1".into(),
        measured_facts,
        interpretations,
        unknowns,
        conflicts,
        recommendations,
        available_evidence_count: available.len(),
        unavailable_evidence_count: unavailable.len(),
    }
}

fn build_field_guide(evidence: &[EvidenceReference]) -> Vec<FieldGuideCard> {
    let mut cards = Vec::new();
    let candidates: Vec<&EvidenceReference> = evidence
        .iter()
        .filter(|item| item.source_type == "survey_candidate" && item.available)
        .collect();
    if !candidates.is_empty() {
        let prominence = candidates
            .iter()
            .filter_map(|item| item.prominence_db)
            .map(|value| format!("{value:.1} dB"))
            .collect::<Vec<_>>()
            .join(", ");
        cards.push(FieldGuideCard { rule_id:"energy-relative".into(), title:"Relative prominence is a comparison, not power".into(), measured:if prominence.is_empty() { "A linked survey candidate is stored, but its prominence metadata is unavailable.".into() } else { format!("Linked survey candidate prominence is {prominence}; the value is relative to the detector's local comparison, not calibrated power.") }, may_suggest:"A measured candidate can deserve a closer look or a deliberate capture.".into(), unknown:"It does not provide calibrated dBm, SNR, modulation, station or transmitter identity.".into(), next_experiment:"Repeat the same bounded range and compare the measured windows, then capture the candidate deliberately.".into() });
        if let Some(pass_count) = candidates
            .iter()
            .filter_map(|item| item.observed_pass_count)
            .max()
            .filter(|count| *count > 1)
        {
            cards.push(FieldGuideCard { rule_id:"survey-repetition".into(), title:"Repeated survey passes show recurrence only within coverage".into(), measured:format!("The linked candidate was observed in {pass_count} survey passes."), may_suggest:"Appearance in multiple passes can make the activity worth investigating again.".into(), unknown:"Missed dwell intervals, gaps and intermittent activity prevent absence or transmitter claims.".into(), next_experiment:"Repeat with the same range and document the number of completed passes and gaps.".into() });
        }
        cards.push(FieldGuideCard { rule_id:"tuner-artifacts".into(), title:"Center and edge artifacts need skepticism".into(), measured:"The linked activity has a recorded frequency region from a bounded survey window.".into(), may_suggest:"A broad feature near a window center or edge may be receiver behavior or local interference.".into(), unknown:"The survey alone cannot separate an artifact from RF energy in every case.".into(), next_experiment:"Retune with overlapping windows and check whether the feature moves with the tuner.".into() });
    }
    for capture in evidence
        .iter()
        .filter(|item| item.source_type == "lab_capture" && item.available)
    {
        let measured = match (capture.capture_datatype.as_deref(), capture.capture_sample_rate_hz, capture.capture_duration_seconds) {
            (Some(datatype), Some(rate), Some(duration)) => format!("The verified capture stores {datatype} samples at {rate:.0} samples/s for {duration:.3} s."),
            _ => "The verified capture is linked, but format, rate, or duration metadata is unavailable.".into(),
        };
        cards.push(FieldGuideCard { rule_id:"capture-quality".into(), title:"A capture preserves samples, not an interpretation".into(), measured, may_suggest:"A repeatable spectrum feature can guide a narrower replay or future demodulation test.".into(), unknown:"Without a selected analysis, clipping, saturation and protocol meaning remain unknown.".into(), next_experiment:"Inspect the same capture at another time window and record any quality warning before forming a hypothesis.".into() });
    }
    if let Some(observation) = evidence
        .iter()
        .find(|item| item.source_type == "observation" && item.available)
    {
        cards.push(FieldGuideCard { rule_id:"decode-boundary".into(), title:"Decoded protocol data is different from observed RF energy".into(), measured:format!("A saved decoder observation is linked as {} at {}.", observation.title, observation.recorded_at_ms.map(|value| value.to_string()).unwrap_or_else(|| "an unknown time".into())), may_suggest:"A decoder-compatible message was emitted for that session.".into(), unknown:"It does not prove a unique physical device, location or that nearby spectral activity is the same source.".into(), next_experiment:"Compare another real observation and keep the protocol/model as a user hypothesis, not a confirmed identity.".into() });
    }
    if evidence.iter().any(|item| {
        item.source_type == "journal_session"
            && item.quality == "rf_survey_live"
            && item.available
            && item.session_outcome.as_deref() == Some("completed")
            && item.survey_completed_windows.unwrap_or(0) > 0
            && item.survey_candidate_count == Some(0)
    }) {
        cards.push(FieldGuideCard { rule_id:"empty-survey".into(), title:"An empty short survey is a bounded result".into(), measured:"The completed survey stored zero eligible candidates across its completed sampled windows.".into(), may_suggest:"The activity was below this detector's relative threshold or outside the observed windows.".into(), unknown:"It does not establish that no transmission occurred in the requested range.".into(), next_experiment:"Repeat at another time, increase deliberate coverage within limits, or choose a focused capture.".into() });
    }
    cards
}

fn investigation_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Investigation> {
    Ok(Investigation {
        investigation_id: row.get(0)?,
        title: row.get(1)?,
        description: row.get(2)?,
        frequency_hz: row.get(3)?,
        range_start_hz: row.get(4)?,
        range_end_hz: row.get(5)?,
        identity_status: row.get(6)?,
        archived: row.get::<_, i64>(7)? != 0,
        created_at_ms: row.get(8)?,
        updated_at_ms: row.get(9)?,
        entry_count: row.get(10)?,
        evidence_count: row.get(11)?,
    })
}
fn research_entry_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ResearchEntry> {
    Ok(ResearchEntry {
        entry_id: row.get(0)?,
        investigation_id: row.get(1)?,
        entry_type: row.get(2)?,
        body: row.get(3)?,
        hypothesis_status: row.get(4)?,
        created_at_ms: row.get(5)?,
        edited_at_ms: row.get(6)?,
    })
}
fn specimen_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CollectionSpecimen> {
    Ok(CollectionSpecimen {
        specimen_id: row.get(0)?,
        name: row.get(1)?,
        identity_status: row.get(2)?,
        notes: row.get(3)?,
        classification: row.get(4)?,
        investigation_id: row.get(5)?,
        created_at_ms: row.get(6)?,
        updated_at_ms: row.get(7)?,
        evidence_count: row.get(8)?,
    })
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

#[tauri::command]
pub async fn list_investigations(
    state: State<'_, JournalStore>,
    include_archived: Option<bool>,
) -> Result<Vec<Investigation>, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.list_investigations(include_archived.unwrap_or(false))
    })
    .await
    .map_err(|e| format!("research read worker failed: {e}"))?
}
#[tauri::command]
pub async fn get_investigation(
    state: State<'_, JournalStore>,
    investigation_id: String,
) -> Result<Option<InvestigationDetail>, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.get_investigation(&investigation_id))
        .await
        .map_err(|e| format!("research read worker failed: {e}"))?
}
#[tauri::command]
pub async fn list_investigation_evidence(
    state: State<'_, JournalStore>,
) -> Result<Vec<EvidenceReference>, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.list_evidence())
        .await
        .map_err(|e| format!("research read worker failed: {e}"))?
}
#[tauri::command]
pub async fn create_investigation(
    state: State<'_, JournalStore>,
    request: CreateInvestigationRequest,
) -> Result<String, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.create_investigation(&request))
        .await
        .map_err(|e| format!("research write worker failed: {e}"))?
}
#[tauri::command]
pub async fn update_investigation(
    state: State<'_, JournalStore>,
    investigation_id: String,
    request: UpdateInvestigationRequest,
) -> Result<(), String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.update_investigation(&investigation_id, &request)
    })
    .await
    .map_err(|e| format!("research write worker failed: {e}"))?
}
#[tauri::command]
pub async fn archive_investigation(
    state: State<'_, JournalStore>,
    investigation_id: String,
    archived: bool,
) -> Result<(), String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.archive_investigation(&investigation_id, archived)
    })
    .await
    .map_err(|e| format!("research write worker failed: {e}"))?
}
#[tauri::command]
pub async fn add_research_entry(
    state: State<'_, JournalStore>,
    investigation_id: String,
    request: CreateResearchEntryRequest,
) -> Result<String, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.add_research_entry(&investigation_id, &request)
    })
    .await
    .map_err(|e| format!("research write worker failed: {e}"))?
}
#[tauri::command]
pub async fn link_investigation_evidence(
    state: State<'_, JournalStore>,
    investigation_id: String,
    evidence: Vec<EvidenceInput>,
) -> Result<(), String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.link_investigation_evidence(&investigation_id, &evidence)
    })
    .await
    .map_err(|e| format!("research write worker failed: {e}"))?
}
#[tauri::command]
pub async fn create_experiment(
    state: State<'_, JournalStore>,
    investigation_id: String,
    request: CreateExperimentRequest,
) -> Result<String, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.create_experiment(&investigation_id, &request)
    })
    .await
    .map_err(|e| format!("experiment write worker failed: {e}"))?
}
#[tauri::command]
pub async fn record_experiment_outcome(
    state: State<'_, JournalStore>,
    experiment_id: String,
    request: RecordExperimentOutcomeRequest,
) -> Result<(), String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.record_experiment_outcome(&experiment_id, &request)
    })
    .await
    .map_err(|e| format!("experiment write worker failed: {e}"))?
}

#[tauri::command]
pub async fn attach_experiment_evidence(
    state: State<'_, JournalStore>,
    experiment_id: String,
    evidence: Vec<EvidenceInput>,
) -> Result<(), String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.attach_experiment_evidence(&experiment_id, &evidence)
    })
    .await
    .map_err(|e| format!("experiment evidence write worker failed: {e}"))?
}
#[tauri::command]
pub async fn create_experiment_comparison(
    state: State<'_, JournalStore>,
    experiment_id: String,
    request: CreateExperimentComparisonRequest,
) -> Result<ExperimentComparison, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.create_experiment_comparison(&experiment_id, &request)
    })
    .await
    .map_err(|e| format!("comparison worker failed: {e}"))?
}
#[tauri::command]
pub async fn save_experiment_learning(
    state: State<'_, JournalStore>,
    comparison_id: String,
    request: SaveExperimentLearningRequest,
) -> Result<(), String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.save_experiment_learning(&comparison_id, &request)
    })
    .await
    .map_err(|e| format!("learning worker failed: {e}"))?
}
#[tauri::command]
pub async fn list_collection_specimens(
    state: State<'_, JournalStore>,
) -> Result<Vec<CollectionSpecimen>, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.list_specimens())
        .await
        .map_err(|e| format!("collection read worker failed: {e}"))?
}
#[tauri::command]
pub async fn create_collection_specimen(
    state: State<'_, JournalStore>,
    request: CreateSpecimenRequest,
) -> Result<String, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.create_specimen(&request))
        .await
        .map_err(|e| format!("collection write worker failed: {e}"))?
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
        transaction.execute_batch("CREATE TABLE sessions (run_id TEXT PRIMARY KEY, source_kind TEXT NOT NULL CHECK (source_kind IN ('rtl_433_live','weather_radio_live','iq_capture_live')), created_at_ms INTEGER NOT NULL, started_at_ms INTEGER, ended_at_ms INTEGER, decoder_name TEXT NOT NULL, decoder_version TEXT, configured_frequency_hz INTEGER NOT NULL, max_duration_seconds INTEGER NOT NULL, listening_duration_ms INTEGER, receiver_snapshot_json TEXT NOT NULL, outcome TEXT CHECK (outcome IS NULL OR outcome IN ('ended','stopped','timeout','failed','cleanup_uncertain','interrupted')), exit_code INTEGER, observation_count INTEGER NOT NULL DEFAULT 0); CREATE TABLE observations (observation_id TEXT PRIMARY KEY, session_id TEXT NOT NULL REFERENCES sessions(run_id) ON DELETE CASCADE, line_number INTEGER NOT NULL, raw_json TEXT NOT NULL, fields_json TEXT NOT NULL, source_kind TEXT NOT NULL CHECK (source_kind = 'rtl_433_live'), receipt_timestamp_ms INTEGER NOT NULL, decoder_timestamp_json TEXT, model TEXT, protocol_json TEXT, configured_frequency_hz INTEGER NOT NULL, reported_frequency_json TEXT, reported_rssi_json TEXT, reported_snr_json TEXT, UNIQUE(session_id, line_number)); CREATE TABLE session_diagnostics (diagnostic_id INTEGER PRIMARY KEY AUTOINCREMENT, session_id TEXT NOT NULL REFERENCES sessions(run_id) ON DELETE CASCADE, source TEXT NOT NULL, message TEXT NOT NULL, recorded_at_ms INTEGER NOT NULL); CREATE INDEX sessions_recent ON sessions(created_at_ms DESC); CREATE INDEX observations_session ON observations(session_id, line_number); CREATE INDEX diagnostics_session ON session_diagnostics(session_id, diagnostic_id); PRAGMA user_version = 1;").map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
    }
    if version < 2 {
        let transaction = connection.unchecked_transaction().map_err(db_error)?;
        transaction.execute_batch("CREATE TABLE discoveries (discovery_id TEXT PRIMARY KEY, title TEXT NOT NULL CHECK (length(trim(title)) BETWEEN 1 AND 120), note TEXT, evidence_label TEXT NOT NULL CHECK (evidence_label IN ('unidentified','candidate','user_labeled')), created_at_ms INTEGER NOT NULL, updated_at_ms INTEGER NOT NULL); CREATE TABLE discovery_observation_links (discovery_id TEXT NOT NULL REFERENCES discoveries(discovery_id) ON DELETE CASCADE, observation_id TEXT NOT NULL REFERENCES observations(observation_id) ON DELETE CASCADE, evidence_label TEXT NOT NULL CHECK (evidence_label IN ('unidentified','candidate','user_labeled')), PRIMARY KEY (discovery_id, observation_id)); CREATE INDEX discoveries_recent ON discoveries(updated_at_ms DESC); CREATE INDEX discovery_links_observation ON discovery_observation_links(observation_id); PRAGMA user_version = 2;").map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
    }
    if version < 3 {
        let transaction = connection.unchecked_transaction().map_err(db_error)?;
        let columns = [
            (
                "profile_id",
                "ALTER TABLE sessions ADD COLUMN profile_id TEXT NOT NULL DEFAULT 'wireless_433_fixed'",
            ),
            (
                "profile_version",
                "ALTER TABLE sessions ADD COLUMN profile_version INTEGER NOT NULL DEFAULT 1",
            ),
            (
                "configured_frequencies_json",
                "ALTER TABLE sessions ADD COLUMN configured_frequencies_json TEXT NOT NULL DEFAULT '[433920000]'",
            ),
            (
                "hopping",
                "ALTER TABLE sessions ADD COLUMN hopping INTEGER NOT NULL DEFAULT 0",
            ),
            (
                "dwell_seconds",
                "ALTER TABLE sessions ADD COLUMN dwell_seconds INTEGER",
            ),
            (
                "sample_rate_hz",
                "ALTER TABLE sessions ADD COLUMN sample_rate_hz INTEGER",
            ),
            (
                "coverage_kind",
                "ALTER TABLE sessions ADD COLUMN coverage_kind TEXT NOT NULL DEFAULT 'fixed'",
            ),
            (
                "coverage_note",
                "ALTER TABLE sessions ADD COLUMN coverage_note TEXT NOT NULL DEFAULT 'Historical session: configured frequency was 433.92 MHz; exact tune intervals were not measured.'",
            ),
            (
                "requested_profile_json",
                "ALTER TABLE sessions ADD COLUMN requested_profile_json TEXT NOT NULL DEFAULT '{\"profileId\":\"wireless_433_fixed\",\"durationSeconds\":60}'",
            ),
            (
                "effective_plan_json",
                "ALTER TABLE sessions ADD COLUMN effective_plan_json TEXT NOT NULL DEFAULT '{\"engine\":\"rtl_433\",\"profileId\":\"wireless_433_fixed\",\"profileVersion\":1,\"frequenciesHz\":[433920000],\"hopping\":false,\"dwellSeconds\":null,\"durationSeconds\":60,\"sampleRateHz\":null,\"coverageKind\":\"fixed\",\"coverageNote\":\"Historical session: configured frequency was 433.92 MHz; exact tune intervals were not measured.\"}'",
            ),
        ];
        for (column, statement) in columns {
            let exists: i64 = transaction
                .query_row(
                    "SELECT COUNT(*) FROM pragma_table_info('sessions') WHERE name = ?1",
                    params![column],
                    |row| row.get(0),
                )
                .map_err(db_error)?;
            if exists == 0 {
                transaction.execute(statement, []).map_err(db_error)?;
            }
        }
        transaction
            .execute_batch("PRAGMA user_version = 3;")
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
    }
    if version < 4 {
        let transaction = connection.unchecked_transaction().map_err(db_error)?;
        transaction
            .execute_batch(
                "DROP INDEX IF EXISTS observations_session;
                 DROP INDEX IF EXISTS discovery_links_observation;
                 ALTER TABLE observations RENAME TO observations_v3;
                 ALTER TABLE discovery_observation_links RENAME TO discovery_observation_links_v3;
                 CREATE TABLE observations (observation_id TEXT PRIMARY KEY, session_id TEXT NOT NULL REFERENCES sessions(run_id) ON DELETE CASCADE, line_number INTEGER NOT NULL, raw_json TEXT NOT NULL, fields_json TEXT NOT NULL, source_kind TEXT NOT NULL CHECK (source_kind = 'rtl_433_live'), receipt_timestamp_ms INTEGER NOT NULL, decoder_timestamp_json TEXT, model TEXT, protocol_json TEXT, configured_frequency_hz INTEGER, reported_frequency_json TEXT, reported_rssi_json TEXT, reported_snr_json TEXT, UNIQUE(session_id, line_number));
                 CREATE TABLE discovery_observation_links (discovery_id TEXT NOT NULL REFERENCES discoveries(discovery_id) ON DELETE CASCADE, observation_id TEXT NOT NULL REFERENCES observations(observation_id) ON DELETE CASCADE, evidence_label TEXT NOT NULL CHECK (evidence_label IN ('unidentified','candidate','user_labeled')), PRIMARY KEY (discovery_id, observation_id));
                 INSERT INTO observations (observation_id, session_id, line_number, raw_json, fields_json, source_kind, receipt_timestamp_ms, decoder_timestamp_json, model, protocol_json, configured_frequency_hz, reported_frequency_json, reported_rssi_json, reported_snr_json)
                   SELECT observation_id, session_id, line_number, raw_json, fields_json, source_kind, receipt_timestamp_ms, decoder_timestamp_json, model, protocol_json, NULLIF(configured_frequency_hz, 0), reported_frequency_json, reported_rssi_json, reported_snr_json FROM observations_v3;
                 INSERT INTO discovery_observation_links (discovery_id, observation_id, evidence_label)
                   SELECT discovery_id, observation_id, evidence_label FROM discovery_observation_links_v3;
                 DROP TABLE discovery_observation_links_v3;
                 DROP TABLE observations_v3;
                 CREATE INDEX observations_session ON observations(session_id, line_number);
                 CREATE INDEX discovery_links_observation ON discovery_observation_links(observation_id);
                 PRAGMA user_version = 4;",
            )
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
    }
    if version < 5 {
        connection
            .pragma_update(None, "foreign_keys", "OFF")
            .map_err(db_error)?;
        connection
            .pragma_update(None, "legacy_alter_table", "ON")
            .map_err(db_error)?;
        let transaction = connection.unchecked_transaction().map_err(db_error)?;
        transaction.execute_batch(
            "DROP INDEX IF EXISTS sessions_recent;
             ALTER TABLE sessions RENAME TO sessions_v4;
              CREATE TABLE sessions (run_id TEXT PRIMARY KEY, source_kind TEXT NOT NULL CHECK (source_kind IN ('rtl_433_live','weather_radio_live','iq_capture_live')), created_at_ms INTEGER NOT NULL, started_at_ms INTEGER, ended_at_ms INTEGER, decoder_name TEXT NOT NULL, decoder_version TEXT, configured_frequency_hz INTEGER NOT NULL, max_duration_seconds INTEGER NOT NULL, listening_duration_ms INTEGER, receiver_snapshot_json TEXT NOT NULL, profile_id TEXT NOT NULL, profile_version INTEGER NOT NULL, configured_frequencies_json TEXT NOT NULL, hopping INTEGER NOT NULL, dwell_seconds INTEGER, sample_rate_hz INTEGER, coverage_kind TEXT NOT NULL, coverage_note TEXT NOT NULL, requested_profile_json TEXT NOT NULL, effective_plan_json TEXT NOT NULL, outcome TEXT CHECK (outcome IS NULL OR outcome IN ('ended','stopped','timeout','failed','cleanup_uncertain','interrupted')), exit_code INTEGER, observation_count INTEGER NOT NULL DEFAULT 0);
             INSERT INTO sessions SELECT run_id, source_kind, created_at_ms, started_at_ms, ended_at_ms, decoder_name, decoder_version, configured_frequency_hz, max_duration_seconds, listening_duration_ms, receiver_snapshot_json, profile_id, profile_version, configured_frequencies_json, hopping, dwell_seconds, sample_rate_hz, coverage_kind, coverage_note, requested_profile_json, effective_plan_json, outcome, exit_code, observation_count FROM sessions_v4;
             DROP TABLE sessions_v4;
             CREATE INDEX sessions_recent ON sessions(created_at_ms DESC);
             PRAGMA user_version = 5;",
        ).map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(db_error)?;
        connection
            .pragma_update(None, "legacy_alter_table", "OFF")
            .map_err(db_error)?;
    }
    if version < 6 {
        let transaction = connection.unchecked_transaction().map_err(db_error)?;
        transaction
            .execute_batch("CREATE TABLE IF NOT EXISTS lab_captures (capture_id TEXT PRIMARY KEY, title TEXT NOT NULL, source_kind TEXT NOT NULL CHECK (source_kind IN ('imported_real_user_declared','generated_synthetic_fixture')), source_name TEXT NOT NULL, data_sha256 TEXT NOT NULL, data_bytes INTEGER NOT NULL, datatype TEXT NOT NULL, sample_rate_hz REAL NOT NULL, center_frequency_hz REAL, sample_count INTEGER NOT NULL, duration_seconds REAL NOT NULL, notes TEXT NOT NULL DEFAULT '', imported_at_ms INTEGER NOT NULL, integrity TEXT NOT NULL); CREATE INDEX IF NOT EXISTS lab_captures_recent ON lab_captures(imported_at_ms DESC); PRAGMA user_version = 6;")
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
    }
    if version < 7 {
        let transaction = connection.unchecked_transaction().map_err(db_error)?;
        let exists: i64 = transaction
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('lab_captures') WHERE name = 'interpretation_key'",
                [],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if exists == 0 {
            transaction
                .execute(
                    "ALTER TABLE lab_captures ADD COLUMN interpretation_key TEXT NOT NULL DEFAULT ''",
                    [],
                )
                .map_err(db_error)?;
        }
        transaction
            .execute(
                "UPDATE lab_captures SET interpretation_key = capture_id WHERE interpretation_key = ''",
                [],
            )
            .map_err(db_error)?;
        transaction
            .execute_batch(
                "CREATE INDEX IF NOT EXISTS lab_captures_interpretation ON lab_captures(interpretation_key); PRAGMA user_version = 7;",
            )
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
    }
    if version < 8 {
        let transaction = connection.unchecked_transaction().map_err(db_error)?;
        let exists: i64 = transaction
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('lab_captures') WHERE name = 'parameter_corrections'",
                [],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if exists == 0 {
            transaction
                .execute(
                    "ALTER TABLE lab_captures ADD COLUMN parameter_corrections TEXT NOT NULL DEFAULT '[]'",
                    [],
                )
                .map_err(db_error)?;
        }
        transaction
            .execute_batch("PRAGMA user_version = 8;")
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
    }
    if version < 9 {
        let transaction = connection.unchecked_transaction().map_err(db_error)?;
        let exists: i64 = transaction
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('sessions') WHERE name = 'capture_id'",
                [],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        if exists == 0 {
            transaction
                .execute("ALTER TABLE sessions ADD COLUMN capture_id TEXT", [])
                .map_err(db_error)?;
        }
        transaction
            .execute_batch("PRAGMA user_version = 9;")
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
    }
    if version < 10 {
        let preserved_indexes: Vec<String> = connection
            .prepare("SELECT sql FROM sqlite_master WHERE type = 'index' AND tbl_name = 'sessions' AND sql IS NOT NULL")
            .map_err(db_error)?
            .query_map([], |row| row.get(0))
            .map_err(db_error)?
            .map(|row| row.map_err(db_error))
            .collect::<Result<Vec<_>, _>>()?;
        let preserved_triggers: Vec<String> = connection
            .prepare("SELECT sql FROM sqlite_master WHERE type = 'trigger' AND tbl_name = 'sessions' AND sql IS NOT NULL")
            .map_err(db_error)?
            .query_map([], |row| row.get(0))
            .map_err(db_error)?
            .map(|row| row.map_err(db_error))
            .collect::<Result<Vec<_>, _>>()?;
        connection
            .pragma_update(None, "foreign_keys", "OFF")
            .map_err(db_error)?;
        let migration = (|| {
            let transaction = connection.unchecked_transaction().map_err(db_error)?;
            transaction
                .execute_batch(
                    "CREATE TABLE sessions_v10 (run_id TEXT PRIMARY KEY, source_kind TEXT NOT NULL CHECK (source_kind IN ('rtl_433_live','weather_radio_live','iq_capture_live')), created_at_ms INTEGER NOT NULL, started_at_ms INTEGER, ended_at_ms INTEGER, decoder_name TEXT NOT NULL, decoder_version TEXT, configured_frequency_hz INTEGER NOT NULL, max_duration_seconds INTEGER NOT NULL, listening_duration_ms INTEGER, receiver_snapshot_json TEXT NOT NULL, profile_id TEXT NOT NULL, profile_version INTEGER NOT NULL, configured_frequencies_json TEXT NOT NULL, hopping INTEGER NOT NULL, dwell_seconds INTEGER, sample_rate_hz INTEGER, coverage_kind TEXT NOT NULL, coverage_note TEXT NOT NULL, requested_profile_json TEXT NOT NULL, effective_plan_json TEXT NOT NULL, outcome TEXT CHECK (outcome IS NULL OR outcome IN ('ended','stopped','timeout','failed','cleanup_uncertain','interrupted')), exit_code INTEGER, observation_count INTEGER NOT NULL DEFAULT 0, capture_id TEXT);
                     INSERT INTO sessions_v10 SELECT run_id, source_kind, created_at_ms, started_at_ms, ended_at_ms, decoder_name, decoder_version, configured_frequency_hz, max_duration_seconds, listening_duration_ms, receiver_snapshot_json, profile_id, profile_version, configured_frequencies_json, hopping, dwell_seconds, sample_rate_hz, coverage_kind, coverage_note, requested_profile_json, effective_plan_json, outcome, exit_code, observation_count, capture_id FROM sessions;
                     DROP TABLE sessions;
                     ALTER TABLE sessions_v10 RENAME TO sessions;
                     PRAGMA user_version = 10;",
                )
                .map_err(db_error)?;
            transaction
                .execute_batch("CREATE INDEX sessions_recent ON sessions(created_at_ms DESC);")
                .map_err(db_error)?;
            for index in preserved_indexes {
                if !index.contains("sessions_recent") {
                    transaction.execute_batch(&index).map_err(db_error)?;
                }
            }
            for trigger in preserved_triggers {
                transaction.execute_batch(&trigger).map_err(db_error)?;
            }
            transaction.commit().map_err(db_error)
        })();
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(db_error)?;
        migration?;
        verify_database_integrity(connection)?;
    }
    if version < 11 {
        if table_exists(connection, "sessions_v10")? {
            return Err("incomplete v11 migration found sessions_v10; refusing to guess at foreign-key repair".into());
        }
        connection
            .pragma_update(None, "foreign_keys", "OFF")
            .map_err(db_error)?;
        let migration = (|| {
            let preserved_indexes: Vec<String> = connection
            .prepare("SELECT sql FROM sqlite_master WHERE type = 'index' AND tbl_name = 'sessions' AND sql IS NOT NULL")
            .map_err(db_error)?
            .query_map([], |row| row.get(0))
            .map_err(db_error)?
            .map(|row| row.map_err(db_error))
            .collect::<Result<Vec<_>, _>>()?;
            let preserved_triggers: Vec<String> = connection
            .prepare("SELECT sql FROM sqlite_master WHERE type = 'trigger' AND tbl_name = 'sessions' AND sql IS NOT NULL")
            .map_err(db_error)?
            .query_map([], |row| row.get(0))
            .map_err(db_error)?
            .map(|row| row.map_err(db_error))
            .collect::<Result<Vec<_>, _>>()?;
            let transaction = connection.unchecked_transaction().map_err(db_error)?;
            transaction
            .execute_batch(
                "CREATE TABLE sessions_v11 (run_id TEXT PRIMARY KEY, source_kind TEXT NOT NULL CHECK (source_kind IN ('rtl_433_live','weather_radio_live','iq_capture_live','rf_survey_live')), created_at_ms INTEGER NOT NULL, started_at_ms INTEGER, ended_at_ms INTEGER, decoder_name TEXT NOT NULL, decoder_version TEXT, configured_frequency_hz INTEGER NOT NULL, max_duration_seconds INTEGER NOT NULL, listening_duration_ms INTEGER, receiver_snapshot_json TEXT NOT NULL, profile_id TEXT NOT NULL, profile_version INTEGER NOT NULL, configured_frequencies_json TEXT NOT NULL, hopping INTEGER NOT NULL, dwell_seconds INTEGER, sample_rate_hz INTEGER, coverage_kind TEXT NOT NULL, coverage_note TEXT NOT NULL, requested_profile_json TEXT NOT NULL, effective_plan_json TEXT NOT NULL, outcome TEXT CHECK (outcome IS NULL OR outcome IN ('ended','empty','stopped','timeout','failed','cleanup_uncertain','interrupted')), exit_code INTEGER, observation_count INTEGER NOT NULL DEFAULT 0, capture_id TEXT);
                 INSERT INTO sessions_v11 SELECT run_id, source_kind, created_at_ms, started_at_ms, ended_at_ms, decoder_name, decoder_version, configured_frequency_hz, max_duration_seconds, listening_duration_ms, receiver_snapshot_json, profile_id, profile_version, configured_frequencies_json, hopping, dwell_seconds, sample_rate_hz, coverage_kind, coverage_note, requested_profile_json, effective_plan_json, outcome, exit_code, observation_count, capture_id FROM sessions;
                 DROP TABLE sessions;
                 ALTER TABLE sessions_v11 RENAME TO sessions;
                 CREATE INDEX sessions_recent ON sessions(created_at_ms DESC);",
            )
            .map_err(db_error)?;
            for index in preserved_indexes {
                if !index.contains("sessions_recent") {
                    transaction.execute_batch(&index).map_err(db_error)?;
                }
            }
            for trigger in preserved_triggers {
                transaction.execute_batch(&trigger).map_err(db_error)?;
            }
            ensure_survey_table(
                &transaction,
                "survey_windows",
                "CREATE TABLE survey_windows (run_id TEXT NOT NULL REFERENCES sessions(run_id) ON DELETE CASCADE, window_index INTEGER NOT NULL, center_frequency_hz INTEGER NOT NULL, coverage_start_hz INTEGER NOT NULL, coverage_end_hz INTEGER NOT NULL, started_at_ms INTEGER NOT NULL, ended_at_ms INTEGER NOT NULL, dwell_seconds INTEGER NOT NULL, sample_count INTEGER NOT NULL, actual_bytes INTEGER NOT NULL, status TEXT NOT NULL, diagnostic TEXT, PRIMARY KEY (run_id, window_index))",
                &[
                    "run_id",
                    "window_index",
                    "center_frequency_hz",
                    "coverage_start_hz",
                    "coverage_end_hz",
                    "started_at_ms",
                    "ended_at_ms",
                    "dwell_seconds",
                    "sample_count",
                    "actual_bytes",
                    "status",
                    "diagnostic",
                ],
                &[&[
                    "run_id",
                    "window_index",
                    "center_frequency_hz",
                    "coverage_start_hz",
                    "coverage_end_hz",
                    "started_at_ms",
                    "ended_at_ms",
                    "dwell_seconds",
                    "sample_count",
                    "actual_bytes",
                    "status",
                    "diagnostic",
                    "pass_index",
                ]],
            )?;
            ensure_survey_table(
                &transaction,
                "survey_candidates",
                "CREATE TABLE survey_candidates (candidate_id TEXT PRIMARY KEY, run_id TEXT NOT NULL REFERENCES sessions(run_id) ON DELETE CASCADE, center_frequency_hz INTEGER NOT NULL, region_start_hz INTEGER NOT NULL, region_end_hz INTEGER NOT NULL, relative_level_db REAL NOT NULL, prominence_db REAL NOT NULL, bin_resolution_hz REAL NOT NULL, window_indices_json TEXT NOT NULL, explanation TEXT NOT NULL, limitations_json TEXT NOT NULL)",
                &[
                    "candidate_id",
                    "run_id",
                    "center_frequency_hz",
                    "region_start_hz",
                    "region_end_hz",
                    "relative_level_db",
                    "prominence_db",
                    "bin_resolution_hz",
                    "window_indices_json",
                    "explanation",
                    "limitations_json",
                ],
                &[&[
                    "candidate_id",
                    "run_id",
                    "center_frequency_hz",
                    "region_start_hz",
                    "region_end_hz",
                    "relative_level_db",
                    "prominence_db",
                    "bin_resolution_hz",
                    "window_indices_json",
                    "explanation",
                    "limitations_json",
                    "measurements_json",
                    "observed_passes_json",
                ]],
            )?;
            transaction.execute_batch("CREATE INDEX IF NOT EXISTS survey_windows_recent ON survey_windows(run_id, window_index); CREATE INDEX IF NOT EXISTS survey_candidates_run ON survey_candidates(run_id, center_frequency_hz);").map_err(db_error)?;
            verify_database_integrity_transaction(&transaction)?;
            transaction
                .execute_batch("PRAGMA user_version = 11;")
                .map_err(db_error)?;
            transaction.commit().map_err(db_error)?;
            Ok::<(), String>(())
        })();
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(db_error)?;
        migration?;
        verify_database_integrity(connection)?;
    }
    if version < 12 {
        let transaction = connection.unchecked_transaction().map_err(db_error)?;
        validate_survey_table(
            &transaction,
            "survey_windows",
            &[
                "run_id",
                "window_index",
                "center_frequency_hz",
                "coverage_start_hz",
                "coverage_end_hz",
                "started_at_ms",
                "ended_at_ms",
                "dwell_seconds",
                "sample_count",
                "actual_bytes",
                "status",
                "diagnostic",
            ],
            &[&[
                "run_id",
                "window_index",
                "center_frequency_hz",
                "coverage_start_hz",
                "coverage_end_hz",
                "started_at_ms",
                "ended_at_ms",
                "dwell_seconds",
                "sample_count",
                "actual_bytes",
                "status",
                "diagnostic",
                "pass_index",
            ]],
        )?;
        validate_survey_table(
            &transaction,
            "survey_candidates",
            &[
                "candidate_id",
                "run_id",
                "center_frequency_hz",
                "region_start_hz",
                "region_end_hz",
                "relative_level_db",
                "prominence_db",
                "bin_resolution_hz",
                "window_indices_json",
                "explanation",
                "limitations_json",
            ],
            &[&[
                "candidate_id",
                "run_id",
                "center_frequency_hz",
                "region_start_hz",
                "region_end_hz",
                "relative_level_db",
                "prominence_db",
                "bin_resolution_hz",
                "window_indices_json",
                "explanation",
                "limitations_json",
                "measurements_json",
                "observed_passes_json",
            ]],
        )?;
        if !column_exists(&transaction, "survey_windows", "pass_index")? {
            transaction
                .execute(
                    "ALTER TABLE survey_windows ADD COLUMN pass_index INTEGER NOT NULL DEFAULT 0",
                    [],
                )
                .map_err(db_error)?;
        }
        if !column_exists(&transaction, "survey_candidates", "measurements_json")? {
            transaction.execute("ALTER TABLE survey_candidates ADD COLUMN measurements_json TEXT NOT NULL DEFAULT '[]'", []).map_err(db_error)?;
        }
        if !column_exists(&transaction, "survey_candidates", "observed_passes_json")? {
            transaction.execute("ALTER TABLE survey_candidates ADD COLUMN observed_passes_json TEXT NOT NULL DEFAULT '[]'", []).map_err(db_error)?;
        }
        verify_database_integrity_transaction(&transaction)?;
        transaction
            .execute_batch("PRAGMA user_version = 12;")
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
    }
    if version < 13 {
        let transaction = connection.unchecked_transaction().map_err(db_error)?;
        transaction.execute_batch("CREATE TABLE IF NOT EXISTS investigations (investigation_id TEXT PRIMARY KEY, title TEXT NOT NULL CHECK(length(trim(title)) BETWEEN 1 AND 160), description TEXT, frequency_hz INTEGER, range_start_hz INTEGER, range_end_hz INTEGER, identity_status TEXT NOT NULL CHECK(identity_status IN ('unknown','tentative','identified')), archived INTEGER NOT NULL DEFAULT 0 CHECK(archived IN (0,1)), created_at_ms INTEGER NOT NULL, updated_at_ms INTEGER NOT NULL); CREATE TABLE IF NOT EXISTS research_entries (entry_id TEXT PRIMARY KEY, investigation_id TEXT NOT NULL REFERENCES investigations(investigation_id) ON DELETE CASCADE, entry_type TEXT NOT NULL CHECK(entry_type IN ('hypothesis','observation','question','conclusion','note')), body TEXT NOT NULL CHECK(length(trim(body)) BETWEEN 1 AND 8000), hypothesis_status TEXT CHECK(hypothesis_status IS NULL OR hypothesis_status IN ('untested','supported','contradicted','inconclusive')), created_at_ms INTEGER NOT NULL, edited_at_ms INTEGER); CREATE TABLE IF NOT EXISTS investigation_evidence (investigation_id TEXT NOT NULL REFERENCES investigations(investigation_id) ON DELETE CASCADE, source_type TEXT NOT NULL CHECK(source_type IN ('journal_session','observation','lab_capture','survey_candidate')), source_id TEXT NOT NULL, linked_at_ms INTEGER NOT NULL, PRIMARY KEY(investigation_id,source_type,source_id)); CREATE TABLE IF NOT EXISTS collection_specimens (specimen_id TEXT PRIMARY KEY, name TEXT NOT NULL CHECK(length(trim(name)) BETWEEN 1 AND 160), identity_status TEXT NOT NULL CHECK(identity_status IN ('unidentified','tentative')), notes TEXT, classification TEXT, investigation_id TEXT REFERENCES investigations(investigation_id) ON DELETE SET NULL, created_at_ms INTEGER NOT NULL, updated_at_ms INTEGER NOT NULL); CREATE TABLE IF NOT EXISTS specimen_evidence (specimen_id TEXT NOT NULL REFERENCES collection_specimens(specimen_id) ON DELETE CASCADE, source_type TEXT NOT NULL, source_id TEXT NOT NULL, PRIMARY KEY(specimen_id,source_type,source_id)); CREATE INDEX IF NOT EXISTS investigations_recent ON investigations(updated_at_ms DESC); CREATE INDEX IF NOT EXISTS research_entries_investigation ON research_entries(investigation_id,created_at_ms); CREATE INDEX IF NOT EXISTS investigation_evidence_source ON investigation_evidence(source_type,source_id); CREATE INDEX IF NOT EXISTS specimen_evidence_source ON specimen_evidence(source_type,source_id); PRAGMA user_version=13;").map_err(db_error)?;
        verify_database_integrity_transaction(&transaction)?;
        transaction.commit().map_err(db_error)?;
    }
    if version < 14 {
        let transaction = connection.unchecked_transaction().map_err(db_error)?;
        let experiment_tables = [
            "research_experiments",
            "experiment_evidence",
            "experiment_history",
            "experiment_outcomes",
        ];
        let mut present_tables = 0;
        for table in experiment_tables {
            if table_exists(&transaction, table)? {
                present_tables += 1;
            }
        }
        if present_tables == 0 {
            transaction.execute_batch("CREATE TABLE research_experiments (experiment_id TEXT PRIMARY KEY, investigation_id TEXT NOT NULL REFERENCES investigations(investigation_id) ON DELETE CASCADE, template_id TEXT, template_version INTEGER, question TEXT NOT NULL CHECK(length(trim(question)) BETWEEN 1 AND 2000), purpose TEXT NOT NULL CHECK(length(trim(purpose)) BETWEEN 1 AND 4000), method TEXT NOT NULL CHECK(length(trim(method)) BETWEEN 1 AND 4000), expected_observations TEXT NOT NULL CHECK(length(trim(expected_observations)) BETWEEN 1 AND 4000), limitations TEXT NOT NULL CHECK(length(trim(limitations)) BETWEEN 1 AND 4000), notes TEXT NOT NULL DEFAULT '', planned_settings_json TEXT NOT NULL, status TEXT NOT NULL CHECK(status IN ('planned','in_progress','completed','inconclusive','canceled','failed')), created_at_ms INTEGER NOT NULL, updated_at_ms INTEGER NOT NULL, started_at_ms INTEGER, ended_at_ms INTEGER); CREATE TABLE experiment_evidence (experiment_id TEXT NOT NULL REFERENCES research_experiments(experiment_id) ON DELETE CASCADE, role TEXT NOT NULL CHECK(role IN ('motivation','input','output','comparison','limitation')), source_type TEXT NOT NULL CHECK(source_type IN ('journal_session','observation','lab_capture','survey_candidate')), source_id TEXT NOT NULL, PRIMARY KEY(experiment_id,role,source_type,source_id)); CREATE TABLE experiment_history (history_id INTEGER PRIMARY KEY AUTOINCREMENT, experiment_id TEXT NOT NULL REFERENCES research_experiments(experiment_id) ON DELETE CASCADE, event_type TEXT NOT NULL, from_status TEXT, to_status TEXT, note TEXT, created_at_ms INTEGER NOT NULL); CREATE TABLE experiment_outcomes (outcome_id TEXT PRIMARY KEY, experiment_id TEXT NOT NULL REFERENCES research_experiments(experiment_id) ON DELETE CASCADE, summary TEXT NOT NULL CHECK(length(trim(summary)) BETWEEN 1 AND 8000), evidence_state TEXT NOT NULL CHECK(evidence_state IN ('none','authentic_reference','not_verified')), recorded_at_ms INTEGER NOT NULL); CREATE INDEX experiments_investigation ON research_experiments(investigation_id,created_at_ms DESC); CREATE INDEX experiment_evidence_source ON experiment_evidence(source_type,source_id); CREATE INDEX experiment_history_experiment ON experiment_history(experiment_id,history_id);").map_err(db_error)?;
        } else if present_tables != experiment_tables.len() {
            return Err(
                "journal schema v14 is partially initialized: experiment tables are incomplete"
                    .into(),
            );
        }
        validate_experiment_schema(&transaction)?;
        verify_database_integrity_transaction(&transaction)?;
        transaction
            .execute_batch("PRAGMA user_version = 14;")
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
    }
    if version < 15 {
        let transaction = connection.unchecked_transaction().map_err(db_error)?;
        let tables = [
            "assistant_conversations",
            "assistant_messages",
            "assistant_settings",
        ];
        let present = tables.iter().try_fold(0, |count, table| {
            transaction
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    [table],
                    |row| row.get::<_, i64>(0),
                )
                .map(|exists| count + (exists > 0) as usize)
                .map_err(db_error)
        })?;
        if present != 0 && present != tables.len() {
            return Err(
                "journal schema v15 is partially initialized: assistant tables are incomplete"
                    .into(),
            );
        }
        if present == 0 {
            transaction.execute_batch("CREATE TABLE assistant_conversations (conversation_id TEXT PRIMARY KEY, title TEXT NOT NULL CHECK(length(trim(title)) BETWEEN 1 AND 200), created_at_ms INTEGER NOT NULL, updated_at_ms INTEGER NOT NULL); CREATE TABLE assistant_messages (message_id TEXT PRIMARY KEY, conversation_id TEXT NOT NULL REFERENCES assistant_conversations(conversation_id) ON DELETE CASCADE, role TEXT NOT NULL CHECK(role IN ('user','assistant')), content TEXT NOT NULL, provider TEXT, model TEXT, status TEXT NOT NULL CHECK(status IN ('complete','pending','canceled','failed')), sequence_no INTEGER NOT NULL, created_at_ms INTEGER NOT NULL); CREATE INDEX assistant_messages_conversation ON assistant_messages(conversation_id, sequence_no); CREATE TABLE assistant_settings (settings_id INTEGER PRIMARY KEY CHECK(settings_id = 1), provider TEXT NOT NULL CHECK(provider IN ('ollama','openai')), ollama_endpoint TEXT NOT NULL, ollama_model TEXT, openai_model TEXT NOT NULL, context_message_limit INTEGER NOT NULL CHECK(context_message_limit BETWEEN 2 AND 100), context_char_limit INTEGER NOT NULL CHECK(context_char_limit BETWEEN 4000 AND 200000), updated_at_ms INTEGER NOT NULL); INSERT INTO assistant_settings (settings_id, provider, ollama_endpoint, ollama_model, openai_model, context_message_limit, context_char_limit, updated_at_ms) VALUES (1, 'ollama', 'http://127.0.0.1:11434', NULL, 'gpt-4.1-mini', 24, 48000, 0);").map_err(db_error)?;
        }
        transaction
            .execute_batch("PRAGMA user_version = 15;")
            .map_err(db_error)?;
        verify_database_integrity_transaction(&transaction)?;
        transaction.commit().map_err(db_error)?;
    }
    if version < 16 {
        let transaction = connection.unchecked_transaction().map_err(db_error)?;
        if table_exists(&transaction, "assistant_message_sources")? {
            validate_assistant_message_sources_schema(&transaction)?;
        } else {
            transaction.execute_batch("CREATE TABLE assistant_message_sources (message_id TEXT NOT NULL REFERENCES assistant_messages(message_id) ON DELETE CASCADE, citation_id TEXT NOT NULL, source_type TEXT NOT NULL CHECK(source_type IN ('journal_session','observation','lab_capture','survey_candidate')), source_id TEXT NOT NULL, title TEXT NOT NULL, available INTEGER NOT NULL CHECK(available IN (0,1)), authority TEXT NOT NULL, recorded_at_ms INTEGER, frequency_hz REAL, summary TEXT NOT NULL, quality TEXT NOT NULL, navigation_type TEXT, navigation_id TEXT, PRIMARY KEY(message_id,citation_id)); CREATE INDEX assistant_message_sources_message ON assistant_message_sources(message_id);").map_err(db_error)?;
        }
        validate_assistant_message_sources_schema(&transaction)?;
        transaction
            .execute_batch("PRAGMA user_version = 16;")
            .map_err(db_error)?;
        verify_database_integrity_transaction(&transaction)?;
        transaction.commit().map_err(db_error)?;
    }
    if version < 17 {
        let transaction = connection.unchecked_transaction().map_err(db_error)?;
        transaction.execute_batch("CREATE TABLE IF NOT EXISTS experiment_comparisons (comparison_id TEXT PRIMARY KEY, experiment_id TEXT NOT NULL REFERENCES research_experiments(experiment_id) ON DELETE CASCADE, baseline_source_type TEXT NOT NULL CHECK(baseline_source_type IN ('journal_session','observation','lab_capture','survey_candidate')), baseline_source_id TEXT NOT NULL, follow_up_source_type TEXT NOT NULL CHECK(follow_up_source_type IN ('journal_session','observation','lab_capture','survey_candidate')), follow_up_source_id TEXT NOT NULL, assessment TEXT NOT NULL CHECK(assessment IN ('comparable','limited','not_comparable','insufficient_information')), values_json TEXT NOT NULL, limitations_json TEXT NOT NULL, recommendations_json TEXT NOT NULL, algorithm_version TEXT NOT NULL, created_at_ms INTEGER NOT NULL, UNIQUE(experiment_id,baseline_source_type,baseline_source_id,follow_up_source_type,follow_up_source_id)); CREATE INDEX IF NOT EXISTS experiment_comparisons_experiment ON experiment_comparisons(experiment_id,created_at_ms); CREATE TABLE IF NOT EXISTS experiment_learnings (learning_id TEXT PRIMARY KEY, comparison_id TEXT NOT NULL UNIQUE REFERENCES experiment_comparisons(comparison_id) ON DELETE CASCADE, question TEXT NOT NULL CHECK(length(trim(question)) BETWEEN 1 AND 2000), interpretation TEXT NOT NULL CHECK(length(trim(interpretation)) BETWEEN 1 AND 8000), hypothesis_status TEXT NOT NULL CHECK(hypothesis_status IN ('supported','weakened','unresolved','qualified')), next_investigation TEXT NOT NULL CHECK(length(trim(next_investigation)) BETWEEN 1 AND 4000), created_at_ms INTEGER NOT NULL, updated_at_ms INTEGER NOT NULL); CREATE INDEX IF NOT EXISTS experiment_learnings_comparison ON experiment_learnings(comparison_id);").map_err(db_error)?;
        verify_database_integrity_transaction(&transaction)?;
        transaction
            .execute_batch("PRAGMA user_version = 17;")
            .map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
    }
    if version < 18 {
        let transaction = connection.unchecked_transaction().map_err(db_error)?;
        transaction.execute_batch("CREATE TABLE IF NOT EXISTS satdump_imports (import_id TEXT PRIMARY KEY, source_path TEXT NOT NULL, source_kind TEXT NOT NULL CHECK(source_kind IN ('user_captured_satdump','external_reference','synthetic_test_fixture')), imported_at_ms INTEGER NOT NULL, total_files INTEGER NOT NULL, supported_files INTEGER NOT NULL, decoded_product_count INTEGER NOT NULL, image_product_count INTEGER NOT NULL, unknowns_json TEXT NOT NULL); CREATE TABLE IF NOT EXISTS satdump_files (file_id TEXT PRIMARY KEY, import_id TEXT NOT NULL REFERENCES satdump_imports(import_id) ON DELETE CASCADE, relative_path TEXT NOT NULL, source_path TEXT NOT NULL, byte_size INTEGER NOT NULL, data_sha256 TEXT NOT NULL, kind TEXT NOT NULL, status TEXT NOT NULL, metadata_json TEXT, product_type TEXT, product_instrument TEXT, decoded_product INTEGER NOT NULL CHECK(decoded_product IN (0,1)), image_product INTEGER NOT NULL CHECK(image_product IN (0,1)), available INTEGER NOT NULL CHECK(available IN (0,1)), error TEXT, UNIQUE(import_id,relative_path)); CREATE INDEX IF NOT EXISTS satdump_imports_recent ON satdump_imports(imported_at_ms DESC); CREATE INDEX IF NOT EXISTS satdump_files_import ON satdump_files(import_id,relative_path); PRAGMA user_version = 18;").map_err(db_error)?;
        transaction.commit().map_err(db_error)?;
    }
    if version < 19 {
        let transaction = connection.unchecked_transaction().map_err(db_error)?;
        transaction.execute_batch("CREATE TABLE IF NOT EXISTS lab_feature_analyses (analysis_id TEXT PRIMARY KEY, capture_id TEXT NOT NULL REFERENCES lab_captures(capture_id) ON DELETE CASCADE, source_sha256 TEXT NOT NULL, feature_schema_version TEXT NOT NULL, algorithm_version TEXT NOT NULL, parameters_json TEXT NOT NULL, coverage_json TEXT NOT NULL, features_json TEXT NOT NULL, warnings_json TEXT NOT NULL, created_at_ms INTEGER NOT NULL); CREATE INDEX IF NOT EXISTS lab_feature_analyses_capture ON lab_feature_analyses(capture_id, created_at_ms DESC); PRAGMA user_version = 19;").map_err(db_error)?;
        verify_database_integrity_transaction(&transaction)?;
        transaction.commit().map_err(db_error)?;
    }
    validate_comparison_schema(connection)?;
    validate_assistant_message_sources_schema(connection)?;
    verify_database_integrity(connection)?;
    Ok(())
}

fn validate_comparison_schema(connection: &Connection) -> Result<(), String> {
    for (table, columns) in [
        (
            "experiment_comparisons",
            [
                "comparison_id",
                "experiment_id",
                "baseline_source_type",
                "baseline_source_id",
                "follow_up_source_type",
                "follow_up_source_id",
                "assessment",
                "values_json",
                "limitations_json",
                "recommendations_json",
                "algorithm_version",
                "created_at_ms",
            ]
            .as_slice(),
        ),
        (
            "experiment_learnings",
            [
                "learning_id",
                "comparison_id",
                "question",
                "interpretation",
                "hypothesis_status",
                "next_investigation",
                "created_at_ms",
                "updated_at_ms",
            ]
            .as_slice(),
        ),
    ] {
        if !table_exists(connection, table)? {
            return Err(format!(
                "journal schema v17 is missing required table {table}"
            ));
        }
        let actual = connection
            .prepare(&format!("PRAGMA table_info({table})"))
            .map_err(db_error)?
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(db_error)?
            .map(|row| row.map_err(db_error))
            .collect::<Result<Vec<_>, _>>()?;
        if columns
            .iter()
            .any(|column| !actual.iter().any(|item| item == column))
        {
            return Err(format!(
                "journal schema v17 table {table} has incompatible columns"
            ));
        }
    }
    Ok(())
}

fn validate_assistant_message_sources_schema(connection: &Connection) -> Result<(), String> {
    if !table_exists(connection, "assistant_message_sources")? {
        return Err(
            "journal schema v16 is missing required table assistant_message_sources".into(),
        );
    }
    let expected = [
        "message_id",
        "citation_id",
        "source_type",
        "source_id",
        "title",
        "available",
        "authority",
        "recorded_at_ms",
        "frequency_hz",
        "summary",
        "quality",
        "navigation_type",
        "navigation_id",
    ];
    let actual = connection
        .prepare("PRAGMA table_info(assistant_message_sources)")
        .map_err(db_error)?
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(db_error)?
        .map(|row| row.map_err(db_error))
        .collect::<Result<Vec<_>, _>>()?;
    if actual.len() != expected.len()
        || actual
            .iter()
            .zip(expected)
            .any(|(actual, expected)| actual != expected)
    {
        return Err(
            "journal schema v16 table assistant_message_sources has incompatible columns".into(),
        );
    }
    let definition: String = connection
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name='assistant_message_sources'",
            [],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    let definition: String = definition
        .to_ascii_lowercase()
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect();
    for fragment in [
        "references assistant_messages(message_id) on delete cascade",
        "source_type text not null check(source_type in ('journal_session','observation','lab_capture','survey_candidate'))",
        "available integer not null check(available in (0,1))",
        "primary key(message_id,citation_id)",
    ] {
        if !definition.contains(&fragment.replace(' ', "")) {
            return Err(format!(
                "journal schema v16 table assistant_message_sources has incompatible constraints: missing {fragment}"
            ));
        }
    }
    let index_exists: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name='assistant_message_sources_message' AND tbl_name='assistant_message_sources'",
            [],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    if index_exists != 1 {
        return Err("journal schema v16 is missing index assistant_message_sources_message".into());
    }
    let indexed_columns = connection
        .prepare("PRAGMA index_info(assistant_message_sources_message)")
        .map_err(db_error)?
        .query_map([], |row| row.get::<_, String>(2))
        .map_err(db_error)?
        .map(|row| row.map_err(db_error))
        .collect::<Result<Vec<_>, _>>()?;
    if indexed_columns.len() != 1 || indexed_columns[0] != "message_id" {
        return Err(
            "journal schema v16 index assistant_message_sources_message has incompatible columns"
                .into(),
        );
    }
    Ok(())
}

fn validate_experiment_schema(connection: &Connection) -> Result<(), String> {
    let expected: [(&str, &[&str]); 4] = [
        (
            "research_experiments",
            &[
                "experiment_id",
                "investigation_id",
                "template_id",
                "template_version",
                "question",
                "purpose",
                "method",
                "expected_observations",
                "limitations",
                "notes",
                "planned_settings_json",
                "status",
                "created_at_ms",
                "updated_at_ms",
                "started_at_ms",
                "ended_at_ms",
            ],
        ),
        (
            "experiment_evidence",
            &["experiment_id", "role", "source_type", "source_id"],
        ),
        (
            "experiment_history",
            &[
                "history_id",
                "experiment_id",
                "event_type",
                "from_status",
                "to_status",
                "note",
                "created_at_ms",
            ],
        ),
        (
            "experiment_outcomes",
            &[
                "outcome_id",
                "experiment_id",
                "summary",
                "evidence_state",
                "recorded_at_ms",
            ],
        ),
    ];
    for (table, columns) in expected {
        if !table_exists(connection, table)? {
            return Err(format!(
                "journal schema v14 is missing required table {table}"
            ));
        }
        let sql = format!("PRAGMA table_info({table})");
        let actual = connection
            .prepare(&sql)
            .map_err(db_error)?
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(db_error)?
            .map(|row| row.map_err(db_error))
            .collect::<Result<Vec<_>, _>>()?;
        for column in columns {
            if !actual.iter().any(|item| item == column) {
                return Err(format!(
                    "journal schema v14 table {table} is missing column {column}"
                ));
            }
        }
        let definition: String = connection
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type='table' AND name=?1",
                params![table],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        let definition = definition.to_ascii_lowercase();
        let required_fragments: &[&str] = match table {
            "research_experiments" => &["references investigations", "status text not null check"],
            "experiment_evidence" => &[
                "references research_experiments",
                "role text not null check",
            ],
            "experiment_history" => &["references research_experiments"],
            "experiment_outcomes" => &[
                "references research_experiments",
                "evidence_state text not null check",
            ],
            _ => &[],
        };
        if required_fragments
            .iter()
            .any(|fragment| !definition.contains(fragment))
        {
            return Err(format!(
                "journal schema v14 table {table} has incompatible constraints"
            ));
        }
    }
    Ok(())
}

fn verify_database_integrity(connection: &Connection) -> Result<(), String> {
    let mut foreign_keys = connection
        .prepare("PRAGMA foreign_key_check")
        .map_err(db_error)?;
    if foreign_keys
        .query([])
        .map_err(db_error)?
        .next()
        .map_err(db_error)?
        .is_some()
    {
        return Err("journal migration produced a foreign-key violation".into());
    }
    let integrity: String = connection
        .pragma_query_value(None, "integrity_check", |row| row.get(0))
        .map_err(db_error)?;
    if integrity != "ok" {
        return Err(format!(
            "journal migration integrity check failed: {integrity}"
        ));
    }
    Ok(())
}

fn verify_database_integrity_transaction(transaction: &Transaction<'_>) -> Result<(), String> {
    let mut foreign_keys = transaction
        .prepare("PRAGMA foreign_key_check")
        .map_err(db_error)?;
    if foreign_keys
        .query([])
        .map_err(db_error)?
        .next()
        .map_err(db_error)?
        .is_some()
    {
        return Err("journal migration produced a foreign-key violation".into());
    }
    let integrity: String = transaction
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(db_error)?;
    if integrity != "ok" {
        return Err(format!(
            "journal migration integrity check failed: {integrity}"
        ));
    }
    Ok(())
}

fn table_exists(connection: &Connection, name: &str) -> Result<bool, String> {
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
            [name],
            |row| row.get(0),
        )
        .map_err(db_error)
}

fn ensure_survey_table(
    transaction: &Transaction<'_>,
    table: &str,
    create_sql: &str,
    expected_columns: &[&str],
    compatible_columns: &[&[&str]],
) -> Result<(), String> {
    let exists: bool = transaction
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
            [table],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    if !exists {
        transaction.execute_batch(create_sql).map_err(db_error)?;
        return Ok(());
    }
    validate_survey_table(transaction, table, expected_columns, compatible_columns)
}

fn validate_survey_table(
    transaction: &Transaction<'_>,
    table: &str,
    expected_columns: &[&str],
    compatible_columns: &[&[&str]],
) -> Result<(), String> {
    let exists: bool = transaction
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
            [table],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    if !exists {
        return Err(format!(
            "required {table} table is missing during Task 007C migration"
        ));
    }
    let mut statement = transaction
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(db_error)?;
    let columns = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    if columns != expected_columns
        && !compatible_columns
            .iter()
            .any(|candidate| columns == *candidate)
    {
        return Err(format!(
            "existing {table} schema is incompatible with Task 007C"
        ));
    }
    Ok(())
}

fn column_exists(transaction: &Transaction<'_>, table: &str, column: &str) -> Result<bool, String> {
    transaction
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info(?1) WHERE name = ?2",
            params![table, column],
            |row| row.get::<_, i64>(0),
        )
        .map(|count| count == 1)
        .map_err(db_error)
}

fn lab_capture_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<LabCapture> {
    Ok(LabCapture {
        capture_id: row.get(0)?,
        interpretation_key: row.get(1)?,
        title: row.get(2)?,
        source_kind: row.get(3)?,
        source_name: row.get(4)?,
        data_sha256: row.get(5)?,
        data_bytes: row.get::<_, i64>(6)? as usize,
        datatype: row.get(7)?,
        sample_rate_hz: row.get(8)?,
        center_frequency_hz: row.get(9)?,
        sample_count: row.get::<_, i64>(10)? as usize,
        duration_seconds: row.get(11)?,
        notes: row.get(12)?,
        imported_at_ms: row.get(13)?,
        integrity: row.get(14)?,
        parameter_corrections: serde_json::from_str(&row.get::<_, String>(15)?).unwrap_or_default(),
    })
}

fn recover_incomplete(connection: &Connection) -> Result<(), String> {
    connection.execute("UPDATE sessions SET outcome = 'interrupted', ended_at_ms = COALESCE(ended_at_ms, CAST(strftime('%s','now') AS INTEGER) * 1000), listening_duration_ms = CASE WHEN started_at_ms IS NULL THEN NULL ELSE (COALESCE(ended_at_ms, CAST(strftime('%s','now') AS INTEGER) * 1000) - started_at_ms) END WHERE outcome IS NULL", []).map_err(db_error)?;
    connection.execute("UPDATE assistant_messages SET status = 'failed', content = CASE WHEN trim(content) = '' THEN '[Generation interrupted when RF Pokédex closed.]' ELSE content || char(10) || char(10) || '[Generation interrupted when RF Pokédex closed.]' END WHERE status = 'pending'", []).map(|_| ()).map_err(db_error)
}

fn session_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<JournalSession> {
    let receiver_json: String = row.get(10)?;
    let frequencies_json: String = row.get(16)?;
    let requested_profile_json: String = row.get(22)?;
    let effective_plan_json: String = row.get(23)?;
    let effective_plan_value: serde_json::Value = serde_json::from_str(&effective_plan_json)
        .map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                23,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?;
    Ok(JournalSession {
        run_id: row.get(0)?,
        source_kind: row.get(1)?,
        created_at_ms: row.get(2)?,
        started_at_ms: row.get(3)?,
        ended_at_ms: row.get(4)?,
        decoder_name: row.get(5)?,
        decoder_version: row.get(6)?,
        configured_frequency_hz: row.get(7)?,
        profile_id: row.get(14)?,
        profile_version: row.get(15)?,
        configured_frequencies_hz: serde_json::from_str(&frequencies_json).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                16,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
        hopping: row.get::<_, i64>(17)? != 0,
        dwell_seconds: row.get(18)?,
        sample_rate_hz: row.get(19)?,
        coverage_kind: row.get(20)?,
        coverage_note: row.get(21)?,
        requested_profile: serde_json::from_str(&requested_profile_json).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                22,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
        effective_plan: serde_json::from_value(effective_plan_value.clone()).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                23,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?,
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
        capture_id: row.get(24)?,
        survey_start_frequency_hz: effective_plan_value
            .get("startFrequencyHz")
            .and_then(serde_json::Value::as_u64),
        survey_end_frequency_hz: effective_plan_value
            .get("endFrequencyHz")
            .and_then(serde_json::Value::as_u64),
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
            gain_capabilities: None,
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
    fn v15_upgrade_preserves_assistant_messages_and_source_associations() {
        let path = temp_path("v15-to-v16-assistant-sources");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let connection_id = "conversation-v15";
        let message_id = "message-v15";
        store.with_connection(|connection| {
            connection.execute("INSERT INTO assistant_conversations (conversation_id,title,created_at_ms,updated_at_ms) VALUES (?1,'Historical assistant',1,2)", [connection_id]).map_err(db_error)?;
            connection.execute("INSERT INTO assistant_messages (message_id,conversation_id,role,content,provider,model,status,sequence_no,created_at_ms) VALUES (?1,?2,'assistant','Saved answer','ollama','model','complete',0,2)", params![message_id, connection_id]).map_err(db_error)?;
            connection.execute("DROP TABLE assistant_message_sources", []).map_err(db_error)?;
            connection.pragma_update(None, "user_version", 15).map_err(db_error)
        }).unwrap();
        drop(store);

        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        reopened.with_connection(|connection| {
            connection.execute("INSERT INTO assistant_message_sources (message_id,citation_id,source_type,source_id,title,available,authority,summary,quality) VALUES (?1,'lab_capture:capture-v15','lab_capture','capture-v15','Historical capture',1,'instrument-derived-record','Saved source','verified_at_import')", [message_id]).map_err(db_error)?;
            Ok(())
        }).unwrap();
        drop(reopened);
        let reopened_again = JournalStore::open_for_test(path.clone()).unwrap();
        reopened_again
            .with_connection(|connection| {
                let content: String = connection
                    .query_row(
                        "SELECT content FROM assistant_messages WHERE message_id=?1",
                        [message_id],
                        |row| row.get(0),
                    )
                    .map_err(db_error)?;
                let sources: i64 = connection
                    .query_row(
                        "SELECT COUNT(*) FROM assistant_message_sources WHERE message_id=?1",
                        [message_id],
                        |row| row.get(0),
                    )
                    .map_err(db_error)?;
                assert_eq!(content, "Saved answer");
                assert_eq!(sources, 1);
                Ok(())
            })
            .unwrap();
        let _ = fs::remove_file(path);
    }

    #[test]
    fn incomplete_v16_source_schema_fails_without_repairing_it() {
        let path = temp_path("incomplete-v16-source-schema");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        drop(store);
        let connection = Connection::open(&path).unwrap();
        connection
            .execute("DROP INDEX assistant_message_sources_message", [])
            .unwrap();
        let error = JournalStore::open_for_test(path.clone()).unwrap_err();
        assert!(error.contains("assistant_message_sources") && error.contains("index"));
        let connection = Connection::open(&path).unwrap();
        assert_eq!(
            connection
                .pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            SCHEMA_VERSION
        );
        let index_count: i64 = connection.query_row("SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name='assistant_message_sources_message'", [], |row| row.get(0)).unwrap();
        assert_eq!(index_count, 0);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn deleting_an_assistant_conversation_cascades_to_source_associations() {
        let path = temp_path("assistant-source-cascade");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        store.with_connection(|connection| {
            connection.execute("INSERT INTO assistant_conversations (conversation_id,title,created_at_ms,updated_at_ms) VALUES ('conversation-cascade','Cascade',1,1)", []).map_err(db_error)?;
            connection.execute("INSERT INTO assistant_messages (message_id,conversation_id,role,content,status,sequence_no,created_at_ms) VALUES ('message-cascade','conversation-cascade','assistant','Answer','complete',0,1)", []).map_err(db_error)?;
            connection.execute("INSERT INTO assistant_message_sources (message_id,citation_id,source_type,source_id,title,available,authority,summary,quality) VALUES ('message-cascade','observation:observation-cascade','observation','observation-cascade','Observation',0,'unavailable-record','Unavailable','unknown')", []).map_err(db_error)?;
            connection.execute("DELETE FROM assistant_conversations WHERE conversation_id='conversation-cascade'", []).map_err(db_error)?;
            let count: i64 = connection.query_row("SELECT COUNT(*) FROM assistant_message_sources", [], |row| row.get(0)).map_err(db_error)?;
            assert_eq!(count, 0);
            Ok(())
        }).unwrap();
        let _ = fs::remove_file(path);
    }

    #[test]
    fn fresh_database_accepts_iq_capture_source_kind() {
        let path = temp_path("fresh-iq-source-kind");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let plan = serde_json::json!({
            "engine": "rtl_sdr", "profileId": "iq_capture_cu8", "profileVersion": 1,
            "frequenciesHz": [162350000], "hopping": false, "dwellSeconds": null,
            "durationSeconds": 1, "sampleRateHz": 1024000,
            "coverageKind": "fixed_center_frequency", "coverageNote": "fresh"
        });
        store
            .create_session_with_metadata(
                "fresh-iq",
                "iq_capture_live",
                "rtl_sdr",
                &receiver(),
                10,
                162350000,
                1,
                &serde_json::json!({}),
                &plan,
            )
            .unwrap();
        assert_eq!(
            store
                .get_session("fresh-iq")
                .unwrap()
                .unwrap()
                .session
                .source_kind,
            "iq_capture_live"
        );
        drop(store);
        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        assert_eq!(reopened.list_sessions().unwrap().len(), 1);
        let connection = Connection::open(&path).unwrap();
        assert_eq!(
            connection
                .pragma_query_value(None, "integrity_check", |row| row.get::<_, String>(0))
                .unwrap(),
            "ok"
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn weather_radio_session_persists_without_creating_sensor_observations() {
        let path = temp_path("weather-radio");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let plan = serde_json::json!({
            "engine": "rtl-sdr-tools",
            "profileId": "weather_radio_162450000",
            "profileVersion": 1,
            "frequenciesHz": [162450000],
            "hopping": false,
            "dwellSeconds": null,
            "sampleRateHz": null,
            "coverageKind": "fixed",
            "coverageNote": "audio process liveness does not establish audible reception",
            "durationSeconds": 20
        });
        store
            .create_session_with_metadata(
                "weather-run",
                "weather_radio_live",
                "rtl_fm + pw-play",
                &receiver(),
                10,
                162450000,
                20,
                &serde_json::json!({"profileId":"weather_radio_162450000"}),
                &plan,
            )
            .unwrap();
        store
            .finish_session(
                "weather-run",
                "stopped",
                Some(0),
                30,
                &["audio_status=not_confirmed".into()],
            )
            .unwrap();
        let session = store.get_session("weather-run").unwrap().unwrap().session;
        assert_eq!(session.source_kind, "weather_radio_live");
        assert_eq!(session.configured_frequency_hz, 162450000);
        assert_eq!(session.decoder_name, "rtl_fm + pw-play");
        assert_eq!(session.observation_count, 0);
        assert_eq!(session.outcome.as_deref(), Some("stopped"));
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
        store
            .insert_lab_capture(&LabCapture {
                capture_id: "iq-v1-preserved".into(),
                interpretation_key: "interpretation-v1-preserved".into(),
                title: "Historical capture".into(),
                source_kind: "imported_real_user_declared".into(),
                source_name: "historical.iq".into(),
                data_sha256: "sha256-historical".into(),
                data_bytes: 8,
                datatype: "cu8".into(),
                sample_rate_hz: 1_024_000.0,
                center_frequency_hz: Some(162_350_000.0),
                sample_count: 4,
                duration_seconds: 0.00000390625,
                notes: "preserve this note".into(),
                imported_at_ms: 11,
                integrity: "verified_at_import".into(),
                parameter_corrections: vec![crate::spectrum_lab::ParameterCorrection {
                    corrected_at_ms: 12,
                    previous_sample_rate_hz: 1_000_000.0,
                    sample_rate_hz: 1_024_000.0,
                    previous_center_frequency_hz: None,
                    center_frequency_hz: Some(162_350_000.0),
                    reason: "historical correction".into(),
                }],
            })
            .unwrap();
        drop(store);
        let connection = Connection::open(&path).unwrap();
        connection
            .execute("DROP TABLE discovery_observation_links", [])
            .ok();
        connection.execute("DROP TABLE discoveries", []).ok();
        connection
            .execute("DROP TABLE assistant_message_sources", [])
            .ok();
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
        let capture = reopened
            .get_lab_capture("iq-v1-preserved")
            .unwrap()
            .unwrap();
        assert_eq!(capture.notes, "preserve this note");
        assert_eq!(capture.parameter_corrections.len(), 1);
        assert_eq!(capture.data_sha256, "sha256-historical");
        let second = JournalStore::open_for_test(path.clone()).unwrap();
        assert_eq!(second.list_sessions().unwrap().len(), 1);
        assert_eq!(second.list_lab_captures().unwrap().len(), 1);
        let connection = Connection::open(&path).unwrap();
        let mut foreign_keys = connection.prepare("PRAGMA foreign_key_check").unwrap();
        assert!(foreign_keys.query([]).unwrap().next().unwrap().is_none());
        let interpretation_columns: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('lab_captures') WHERE name = 'interpretation_key'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let correction_columns: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('lab_captures') WHERE name = 'parameter_corrections'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(interpretation_columns, 1);
        assert_eq!(correction_columns, 1);
        assert_eq!(
            connection
                .pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            SCHEMA_VERSION
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn v8_schema_migrates_journal_and_laboratory_records_without_loss() {
        let root = temp_path("v8-upgrade");
        fs::create_dir_all(&root).unwrap();
        let path = root.join("journal.sqlite3");
        let connection = Connection::open(&path).unwrap();
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .unwrap();
        connection.execute_batch(
            "CREATE TABLE sessions (
                run_id TEXT PRIMARY KEY,
                source_kind TEXT NOT NULL CHECK (source_kind IN ('rtl_433_live','weather_radio_live')),
                created_at_ms INTEGER NOT NULL, started_at_ms INTEGER, ended_at_ms INTEGER,
                decoder_name TEXT NOT NULL, decoder_version TEXT, configured_frequency_hz INTEGER NOT NULL,
                max_duration_seconds INTEGER NOT NULL, listening_duration_ms INTEGER,
                receiver_snapshot_json TEXT NOT NULL, profile_id TEXT NOT NULL, profile_version INTEGER NOT NULL,
                configured_frequencies_json TEXT NOT NULL, hopping INTEGER NOT NULL, dwell_seconds INTEGER,
                sample_rate_hz INTEGER, coverage_kind TEXT NOT NULL, coverage_note TEXT NOT NULL,
                requested_profile_json TEXT NOT NULL, effective_plan_json TEXT NOT NULL,
                outcome TEXT, exit_code INTEGER, observation_count INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE observations (
                observation_id TEXT PRIMARY KEY, session_id TEXT NOT NULL REFERENCES sessions(run_id) ON DELETE CASCADE,
                line_number INTEGER NOT NULL, raw_json TEXT NOT NULL, fields_json TEXT NOT NULL,
                source_kind TEXT NOT NULL CHECK (source_kind = 'rtl_433_live'), receipt_timestamp_ms INTEGER NOT NULL,
                decoder_timestamp_json TEXT, model TEXT, protocol_json TEXT, configured_frequency_hz INTEGER,
                reported_frequency_json TEXT, reported_rssi_json TEXT, reported_snr_json TEXT,
                UNIQUE(session_id, line_number)
            );
            CREATE TABLE discoveries (
                discovery_id TEXT PRIMARY KEY, title TEXT NOT NULL, note TEXT, evidence_label TEXT NOT NULL,
                created_at_ms INTEGER NOT NULL, updated_at_ms INTEGER NOT NULL
            );
            CREATE TABLE discovery_observation_links (
                discovery_id TEXT NOT NULL REFERENCES discoveries(discovery_id) ON DELETE CASCADE,
                observation_id TEXT NOT NULL REFERENCES observations(observation_id) ON DELETE CASCADE,
                evidence_label TEXT NOT NULL, PRIMARY KEY (discovery_id, observation_id)
            );
            CREATE TABLE session_diagnostics (
                diagnostic_id INTEGER PRIMARY KEY AUTOINCREMENT,
                session_id TEXT NOT NULL REFERENCES sessions(run_id) ON DELETE CASCADE,
                source TEXT NOT NULL, message TEXT NOT NULL, recorded_at_ms INTEGER NOT NULL
            );
            CREATE TABLE lab_captures (
                capture_id TEXT PRIMARY KEY, title TEXT NOT NULL,
                source_kind TEXT NOT NULL CHECK (source_kind IN ('imported_real_user_declared','generated_synthetic_fixture')),
                source_name TEXT NOT NULL, data_sha256 TEXT NOT NULL, data_bytes INTEGER NOT NULL,
                datatype TEXT NOT NULL, sample_rate_hz REAL NOT NULL, center_frequency_hz REAL,
                sample_count INTEGER NOT NULL, duration_seconds REAL NOT NULL, notes TEXT NOT NULL DEFAULT '',
                imported_at_ms INTEGER NOT NULL, integrity TEXT NOT NULL,
                interpretation_key TEXT NOT NULL DEFAULT '', parameter_corrections TEXT NOT NULL DEFAULT '[]'
            );
            CREATE INDEX sessions_recent ON sessions(created_at_ms DESC);
            CREATE INDEX observations_session ON observations(session_id, line_number);
            CREATE INDEX diagnostics_session ON session_diagnostics(session_id, diagnostic_id);
            CREATE INDEX discoveries_recent ON discoveries(updated_at_ms DESC);
            CREATE INDEX discovery_links_observation ON discovery_observation_links(observation_id);
            CREATE INDEX lab_captures_recent ON lab_captures(imported_at_ms DESC);
            CREATE INDEX lab_captures_interpretation ON lab_captures(interpretation_key);",
        ).unwrap();
        let receiver_json = serde_json::to_string(&receiver()).unwrap();
        let requested = r#"{"profileId":"legacy"}"#;
        let plan = r#"{"engine":"rtl_433","profileId":"wireless_433_fixed","profileVersion":1,"frequenciesHz":[433920000],"hopping":false,"dwellSeconds":null,"durationSeconds":60,"sampleRateHz":null,"coverageKind":"fixed","coverageNote":"legacy"}"#;
        for (run_id, source_kind, decoder, frequency) in [
            (
                "legacy-noaa",
                "weather_radio_live",
                "rtl_fm + pw-play",
                162450000_i64,
            ),
            ("legacy-sensor", "rtl_433_live", "rtl_433", 433920000_i64),
        ] {
            connection.execute(
                "INSERT INTO sessions (run_id, source_kind, created_at_ms, started_at_ms, ended_at_ms, decoder_name, decoder_version, configured_frequency_hz, max_duration_seconds, listening_duration_ms, receiver_snapshot_json, profile_id, profile_version, configured_frequencies_json, hopping, dwell_seconds, sample_rate_hz, coverage_kind, coverage_note, requested_profile_json, effective_plan_json, outcome, exit_code, observation_count) VALUES (?1, ?2, 10, 11, 20, ?3, 'legacy-version', ?4, 60, 9, ?5, 'wireless_433_fixed', 1, '[433920000]', 0, NULL, NULL, 'fixed', 'legacy coverage', ?6, ?7, 'ended', 0, ?8)",
                params![run_id, source_kind, decoder, frequency, receiver_json, requested, plan, if source_kind == "rtl_433_live" { 1 } else { 0 }],
            ).unwrap();
        }
        connection.execute("INSERT INTO observations (observation_id, session_id, line_number, raw_json, fields_json, source_kind, receipt_timestamp_ms, model, configured_frequency_hz) VALUES ('legacy-sensor:1', 'legacy-sensor', 1, '{\"model\":\"legacy-meter\"}', '{\"model\":\"legacy-meter\"}', 'rtl_433_live', 12, 'legacy-meter', 433920000)", []).unwrap();
        connection.execute("INSERT INTO session_diagnostics (session_id, source, message, recorded_at_ms) VALUES ('legacy-noaa', 'stderr', 'legacy audio stopped', 20)", []).unwrap();
        connection.execute("INSERT INTO discoveries (discovery_id, title, note, evidence_label, created_at_ms, updated_at_ms) VALUES ('legacy-discovery', 'Legacy meter', 'keep this note', 'candidate', 13, 14)", []).unwrap();
        connection.execute("INSERT INTO discovery_observation_links (discovery_id, observation_id, evidence_label) VALUES ('legacy-discovery', 'legacy-sensor:1', 'candidate')", []).unwrap();
        let corrections = serde_json::to_string(&vec![crate::spectrum_lab::ParameterCorrection {
            corrected_at_ms: 16,
            previous_sample_rate_hz: 1_000_000.0,
            sample_rate_hz: 1_024_000.0,
            previous_center_frequency_hz: None,
            center_frequency_hz: Some(162_350_000.0),
            reason: "legacy correction".into(),
        }])
        .unwrap();
        connection.execute("INSERT INTO lab_captures (capture_id, title, source_kind, source_name, data_sha256, data_bytes, datatype, sample_rate_hz, center_frequency_hz, sample_count, duration_seconds, notes, imported_at_ms, integrity, interpretation_key, parameter_corrections) VALUES ('legacy-capture', 'Legacy I/Q', 'imported_real_user_declared', 'legacy.cu8', 'legacy-sha', 8, 'cu8', 1024000, 162350000, 4, 0.00000390625, 'preserve this note', 15, 'verified_at_import', 'legacy-interpretation', ?1)", params![corrections]).unwrap();
        let lab_dir = root.join("lab-captures");
        fs::create_dir_all(&lab_dir).unwrap();
        fs::write(
            lab_dir.join("legacy-capture.iq"),
            [1_u8, 2, 3, 4, 5, 6, 7, 8],
        )
        .unwrap();
        connection.pragma_update(None, "user_version", 8).unwrap();
        drop(connection);

        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        assert_eq!(reopened.list_sessions().unwrap().len(), 2);
        assert_eq!(
            reopened
                .get_session("legacy-noaa")
                .unwrap()
                .unwrap()
                .session
                .decoder_name,
            "rtl_fm + pw-play"
        );
        assert_eq!(
            reopened
                .get_session("legacy-sensor")
                .unwrap()
                .unwrap()
                .observations
                .len(),
            1
        );
        assert_eq!(
            reopened
                .get_session("legacy-noaa")
                .unwrap()
                .unwrap()
                .session
                .diagnostics[0]
                .message,
            "legacy audio stopped"
        );
        assert_eq!(
            reopened
                .get_discovery("legacy-discovery")
                .unwrap()
                .unwrap()
                .observations
                .len(),
            1
        );
        let capture = reopened.get_lab_capture("legacy-capture").unwrap().unwrap();
        assert_eq!(capture.notes, "preserve this note");
        assert_eq!(capture.parameter_corrections.len(), 1);
        assert_eq!(capture.parameter_corrections[0].reason, "legacy correction");
        assert_eq!(
            fs::read(lab_dir.join("legacy-capture.iq")).unwrap(),
            [1, 2, 3, 4, 5, 6, 7, 8]
        );
        let second = JournalStore::open_for_test(path.clone()).unwrap();
        assert_eq!(second.list_sessions().unwrap().len(), 2);
        assert_eq!(second.list_lab_captures().unwrap().len(), 1);
        reopened.create_session_with_metadata(
            "new-iq-after-v8",
            "iq_capture_live",
            "rtl_sdr",
            &receiver(),
            30,
            162350000,
            1,
            &serde_json::json!({"profileId":"iq_capture_cu8"}),
            &serde_json::json!({"engine":"rtl_sdr","profileId":"iq_capture_cu8","profileVersion":1,"frequenciesHz":[162350000],"hopping":false,"dwellSeconds":null,"durationSeconds":1,"sampleRateHz":1024000,"coverageKind":"fixed_center_frequency","coverageNote":"test"}),
        ).unwrap();
        assert_eq!(
            reopened
                .get_session("new-iq-after-v8")
                .unwrap()
                .unwrap()
                .session
                .source_kind,
            "iq_capture_live"
        );
        let connection = Connection::open(&path).unwrap();
        let mut foreign_keys = connection.prepare("PRAGMA foreign_key_check").unwrap();
        assert!(foreign_keys.query([]).unwrap().next().unwrap().is_none());
        assert_eq!(
            connection
                .pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            SCHEMA_VERSION
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn v9_schema_migrates_existing_capture_link_column_before_iq_insertion() {
        let path = temp_path("v9-iq-source-kind");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        store.create_session("legacy-v9", &receiver(), 10).unwrap();
        drop(store);
        let connection = Connection::open(&path).unwrap();
        connection
            .pragma_update(None, "foreign_keys", "OFF")
            .unwrap();
        connection.execute_batch(
            "CREATE TABLE sessions_v9 (run_id TEXT PRIMARY KEY, source_kind TEXT NOT NULL CHECK (source_kind IN ('rtl_433_live','weather_radio_live')), created_at_ms INTEGER NOT NULL, started_at_ms INTEGER, ended_at_ms INTEGER, decoder_name TEXT NOT NULL, decoder_version TEXT, configured_frequency_hz INTEGER NOT NULL, max_duration_seconds INTEGER NOT NULL, listening_duration_ms INTEGER, receiver_snapshot_json TEXT NOT NULL, profile_id TEXT NOT NULL, profile_version INTEGER NOT NULL, configured_frequencies_json TEXT NOT NULL, hopping INTEGER NOT NULL, dwell_seconds INTEGER, sample_rate_hz INTEGER, coverage_kind TEXT NOT NULL, coverage_note TEXT NOT NULL, requested_profile_json TEXT NOT NULL, effective_plan_json TEXT NOT NULL, outcome TEXT, exit_code INTEGER, observation_count INTEGER NOT NULL DEFAULT 0, capture_id TEXT);
             INSERT INTO sessions_v9 SELECT run_id, source_kind, created_at_ms, started_at_ms, ended_at_ms, decoder_name, decoder_version, configured_frequency_hz, max_duration_seconds, listening_duration_ms, receiver_snapshot_json, profile_id, profile_version, configured_frequencies_json, hopping, dwell_seconds, sample_rate_hz, coverage_kind, coverage_note, requested_profile_json, effective_plan_json, outcome, exit_code, observation_count, capture_id FROM sessions;
             DROP TABLE sessions;
             ALTER TABLE sessions_v9 RENAME TO sessions;
             CREATE INDEX sessions_recent ON sessions(created_at_ms DESC);
              PRAGMA user_version = 9;",
        ).unwrap();
        connection
            .execute("DROP TABLE assistant_message_sources", [])
            .unwrap();
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .unwrap();
        drop(connection);
        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        reopened.create_session_with_metadata(
            "new-iq-after-v9",
            "iq_capture_live",
            "rtl_sdr",
            &receiver(),
            30,
            162350000,
            1,
            &serde_json::json!({"profileId":"iq_capture_cu8"}),
            &serde_json::json!({"engine":"rtl_sdr","profileId":"iq_capture_cu8","profileVersion":1,"frequenciesHz":[162350000],"hopping":false,"dwellSeconds":null,"durationSeconds":1,"sampleRateHz":1024000,"coverageKind":"fixed_center_frequency","coverageNote":"test"}),
        ).unwrap();
        assert_eq!(
            reopened
                .get_session("legacy-v9")
                .unwrap()
                .unwrap()
                .session
                .capture_id,
            None
        );
        assert_eq!(
            reopened
                .get_session("new-iq-after-v9")
                .unwrap()
                .unwrap()
                .session
                .source_kind,
            "iq_capture_live"
        );
        drop(reopened);
        let second = JournalStore::open_for_test(path.clone()).unwrap();
        assert_eq!(second.list_sessions().unwrap().len(), 2);
        let connection = Connection::open(&path).unwrap();
        let mut foreign_keys = connection.prepare("PRAGMA foreign_key_check").unwrap();
        assert!(foreign_keys.query([]).unwrap().next().unwrap().is_none());
        assert_eq!(
            connection
                .pragma_query_value(None, "integrity_check", |row| row.get::<_, String>(0))
                .unwrap(),
            "ok"
        );
        assert_eq!(
            connection
                .pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            SCHEMA_VERSION
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn v3_migration_converts_unknown_frequency_without_losing_links() {
        let path = temp_path("v3-frequency-migration");
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE sessions (run_id TEXT PRIMARY KEY, source_kind TEXT NOT NULL CHECK (source_kind = 'rtl_433_live'), created_at_ms INTEGER NOT NULL, started_at_ms INTEGER, ended_at_ms INTEGER, decoder_name TEXT NOT NULL, decoder_version TEXT, configured_frequency_hz INTEGER NOT NULL, max_duration_seconds INTEGER NOT NULL, listening_duration_ms INTEGER, receiver_snapshot_json TEXT NOT NULL, outcome TEXT, exit_code INTEGER, observation_count INTEGER NOT NULL DEFAULT 0, profile_id TEXT NOT NULL, profile_version INTEGER NOT NULL, configured_frequencies_json TEXT NOT NULL, hopping INTEGER NOT NULL, dwell_seconds INTEGER, sample_rate_hz INTEGER, coverage_kind TEXT NOT NULL, coverage_note TEXT NOT NULL, requested_profile_json TEXT NOT NULL, effective_plan_json TEXT NOT NULL);
                 CREATE TABLE observations (observation_id TEXT PRIMARY KEY, session_id TEXT NOT NULL REFERENCES sessions(run_id) ON DELETE CASCADE, line_number INTEGER NOT NULL, raw_json TEXT NOT NULL, fields_json TEXT NOT NULL, source_kind TEXT NOT NULL CHECK (source_kind = 'rtl_433_live'), receipt_timestamp_ms INTEGER NOT NULL, decoder_timestamp_json TEXT, model TEXT, protocol_json TEXT, configured_frequency_hz INTEGER NOT NULL, reported_frequency_json TEXT, reported_rssi_json TEXT, reported_snr_json TEXT, UNIQUE(session_id, line_number));
                 CREATE TABLE discoveries (discovery_id TEXT PRIMARY KEY, title TEXT NOT NULL, note TEXT, evidence_label TEXT NOT NULL, created_at_ms INTEGER NOT NULL, updated_at_ms INTEGER NOT NULL);
                 CREATE TABLE discovery_observation_links (discovery_id TEXT NOT NULL REFERENCES discoveries(discovery_id) ON DELETE CASCADE, observation_id TEXT NOT NULL REFERENCES observations(observation_id) ON DELETE CASCADE, evidence_label TEXT NOT NULL, PRIMARY KEY (discovery_id, observation_id));
                 CREATE TABLE session_diagnostics (diagnostic_id INTEGER PRIMARY KEY AUTOINCREMENT, session_id TEXT NOT NULL REFERENCES sessions(run_id) ON DELETE CASCADE, source TEXT NOT NULL, message TEXT NOT NULL, recorded_at_ms INTEGER NOT NULL);
                 CREATE INDEX observations_session ON observations(session_id, line_number);
                 CREATE INDEX discovery_links_observation ON discovery_observation_links(observation_id);",
            )
            .unwrap();
        let receiver_json = serde_json::to_string(&receiver()).unwrap();
        connection
            .execute(
                "INSERT INTO sessions (run_id, source_kind, created_at_ms, decoder_name, decoder_version, configured_frequency_hz, max_duration_seconds, receiver_snapshot_json, outcome, observation_count, profile_id, profile_version, configured_frequencies_json, hopping, dwell_seconds, sample_rate_hz, coverage_kind, coverage_note, requested_profile_json, effective_plan_json) VALUES ('run-v3', 'rtl_433_live', 10, 'rtl_433', '25.12', 315000000, 60, ?1, 'ended', 1, 'wireless_315_433_hop', 1, '[315000000,433920000]', 1, 10, 250000, 'sequential_hop', 'one frequency at a time', '{\"profileId\":\"wireless_315_433_hop\"}', '{\"engine\":\"rtl_433\",\"profileId\":\"wireless_315_433_hop\",\"profileVersion\":1,\"frequenciesHz\":[315000000,433920000],\"hopping\":true,\"dwellSeconds\":10,\"durationSeconds\":60,\"sampleRateHz\":250000,\"coverageKind\":\"sequential_hop\",\"coverageNote\":\"one frequency at a time\"}')",
                params![receiver_json],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO observations (observation_id, session_id, line_number, raw_json, fields_json, source_kind, receipt_timestamp_ms, model, configured_frequency_hz) VALUES ('run-v3:1', 'run-v3', 1, '{\"model\":\"legacy\"}', '{\"model\":\"legacy\"}', 'rtl_433_live', 11, 'legacy', 0)",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO discoveries (discovery_id, title, evidence_label, created_at_ms, updated_at_ms) VALUES ('discovery-v3', 'Legacy evidence', 'candidate', 10, 10)",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO discovery_observation_links (discovery_id, observation_id, evidence_label) VALUES ('discovery-v3', 'run-v3:1', 'candidate')",
                [],
            )
            .unwrap();
        connection.pragma_update(None, "user_version", 3).unwrap();
        drop(connection);

        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        let session = reopened.get_session("run-v3").unwrap().unwrap();
        assert_eq!(session.observations[0].configured_frequency_hz, None);
        assert_eq!(
            reopened
                .get_discovery("discovery-v3")
                .unwrap()
                .unwrap()
                .observations
                .len(),
            1
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn exploration_plan_round_trips_without_polluting_real_observations() {
        let path = temp_path("profile-plan");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let plan = ExplorationPlan {
            engine: "rtl_433".into(),
            profile_id: "wireless_315_433_hop".into(),
            profile_version: 1,
            frequencies_hz: vec![315_000_000, 433_920_000],
            hopping: true,
            dwell_seconds: Some(7),
            duration_seconds: 30,
            sample_rate_hz: Some(250_000),
            coverage_kind: "sequential_hop".into(),
            coverage_note: "one frequency at a time".into(),
            mode: None,
            demodulator: None,
            audio_backend: None,
            audio_format: None,
            audio_rate_hz: None,
            provenance_note: None,
            gain: None,
            command_args: None,
        };
        store
            .create_session_with_plan("run-hop", &receiver(), 10, &plan)
            .unwrap();
        store
            .finish_session("run-hop", "ended", Some(0), 20, &[])
            .unwrap();
        let detail = JournalStore::open_for_test(path.clone())
            .unwrap()
            .get_session("run-hop")
            .unwrap()
            .unwrap();
        assert_eq!(detail.session.profile_id, "wireless_315_433_hop");
        assert_eq!(
            detail.session.configured_frequencies_hz,
            vec![315_000_000, 433_920_000]
        );
        assert!(detail.session.hopping);
        assert_eq!(detail.session.effective_plan.dwell_seconds, Some(7));
        assert!(detail.observations.is_empty());
        let _ = fs::remove_file(path);
    }

    #[test]
    fn observation_frequency_preserves_known_and_unknown_values_and_links() {
        let path = temp_path("observation-frequency");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let plan = ExplorationPlan {
            engine: "rtl_433".into(),
            profile_id: "wireless_315_433_hop".into(),
            profile_version: 1,
            frequencies_hz: vec![315_000_000, 433_920_000],
            hopping: true,
            dwell_seconds: Some(10),
            duration_seconds: 60,
            sample_rate_hz: Some(250_000),
            coverage_kind: "sequential_hop".into(),
            coverage_note: "one frequency at a time".into(),
            mode: None,
            demodulator: None,
            audio_backend: None,
            audio_format: None,
            audio_rate_hz: None,
            provenance_note: None,
            gain: None,
            command_args: None,
        };
        store
            .create_session_with_plan("run-frequency", &receiver(), 10, &plan)
            .unwrap();
        let mut known = parse_json_line("run-frequency", 1, r#"{"model":"known"}"#).unwrap();
        known.configured_frequency_hz = Some(315_000_000);
        let mut unknown = parse_json_line("run-frequency", 2, r#"{"model":"unknown"}"#).unwrap();
        unknown.configured_frequency_hz = None;
        store.record_observation(&known).unwrap();
        store.record_observation(&unknown).unwrap();
        let ids = vec!["run-frequency:1".into(), "run-frequency:2".into()];
        let discovery_id = store
            .create_discovery("Hopping evidence", None, "candidate", &ids, 20)
            .unwrap();
        drop(store);

        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        let detail = reopened.get_session("run-frequency").unwrap().unwrap();
        assert_eq!(
            detail.observations[0].configured_frequency_hz,
            Some(315_000_000)
        );
        assert_eq!(detail.observations[1].configured_frequency_hz, None);
        assert_eq!(
            detail.session.configured_frequencies_hz,
            vec![315_000_000, 433_920_000]
        );
        assert_eq!(
            reopened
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
    fn capture_gain_provenance_survives_journal_reload() {
        let path = temp_path("gain-provenance");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let receiver = receiver();
        store.create_session_with_metadata(
            "iq-gain",
            "iq_capture_live",
            "rtl_sdr",
            &receiver,
            10,
            97_700_000,
            5,
            &serde_json::json!({"centerFrequencyHz": 97_700_000, "durationSeconds": 5, "sampleRateHz": 1_024_000, "gain": {"mode": "manual", "gainDb": 14.0}}),
            &serde_json::json!({"engine":"rtl_sdr","profileId":"iq_capture_cu8","profileVersion":2,"frequenciesHz":[97_700_000],"hopping":false,"dwellSeconds":null,"durationSeconds":5,"sampleRateHz":1_024_000,"coverageKind":"fixed_center_frequency","coverageNote":"test","gain":{"mode":"manual","gainDb":14.0},"commandArgs":["-f","97700000","-g","14.0"]}),
        ).unwrap();
        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        let plan = reopened.get_session("iq-gain").unwrap().unwrap().session.effective_plan;
        assert_eq!(plan.gain.unwrap()["gainDb"], 14.0);
        assert_eq!(plan.command_args.unwrap()[3], "14.0");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn laboratory_catalog_survives_restart_without_touching_sessions() {
        let path = temp_path("lab-catalog");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        store
            .create_session("existing-session", &receiver(), 10)
            .unwrap();
        let capture = LabCapture {
            capture_id: "iq-test-capture".into(),
            interpretation_key: "interpretation-test-capture".into(),
            title: "Known tone".into(),
            source_kind: "imported_real_user_declared".into(),
            source_name: "tone.sigmf-data".into(),
            data_sha256: "abc".into(),
            data_bytes: 8,
            datatype: "cu8".into(),
            sample_rate_hz: 1000.0,
            center_frequency_hz: None,
            sample_count: 4,
            duration_seconds: 0.004,
            notes: "inspect again".into(),
            imported_at_ms: 20,
            integrity: "verified_at_import".into(),
            parameter_corrections: Vec::new(),
        };
        store.insert_lab_capture(&capture).unwrap();
        drop(store);
        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        assert_eq!(
            reopened.list_lab_captures().unwrap()[0].notes,
            "inspect again"
        );
        assert!(reopened.get_session("existing-session").unwrap().is_some());
        let _ = fs::remove_file(path);
    }

    #[test]
    fn iq_capture_finalization_links_verified_capture_atomically() {
        let path = temp_path("iq-finalization");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let plan = serde_json::json!({
            "engine": "rtl_sdr",
            "profileId": "iq_capture_cu8",
            "profileVersion": 1,
            "frequenciesHz": [162350000],
            "hopping": false,
            "dwellSeconds": null,
            "durationSeconds": 1,
            "sampleRateHz": 1024000,
            "coverageKind": "fixed_center_frequency",
            "coverageNote": "fixture",
            "provenanceNote": "fixture"
        });
        store
            .create_session_with_metadata(
                "iq-run",
                "iq_capture_live",
                "rtl_sdr",
                &receiver(),
                10,
                162350000,
                1,
                &serde_json::json!({}),
                &plan,
            )
            .unwrap();
        store
            .mark_started("iq-run", "rtl_sdr", &receiver(), 20)
            .unwrap();
        store
            .insert_lab_capture(&LabCapture {
                capture_id: "iq-capture".into(),
                interpretation_key: "iq-capture".into(),
                title: "fixture".into(),
                source_kind: "imported_real_user_declared".into(),
                source_name: "rtl_sdr live capture iq-run.cu8".into(),
                data_sha256: "sha".into(),
                data_bytes: 2,
                datatype: "cu8".into(),
                sample_rate_hz: 1024000.0,
                center_frequency_hz: Some(162350000.0),
                sample_count: 1,
                duration_seconds: 0.000001,
                notes: String::new(),
                imported_at_ms: 30,
                integrity: "verified_at_import".into(),
                parameter_corrections: Vec::new(),
            })
            .unwrap();
        store
            .finalize_iq_capture("iq-run", "iq-capture", 40, Some(0), &[])
            .unwrap();
        let session = store.get_session("iq-run").unwrap().unwrap().session;
        assert_eq!(session.capture_id.as_deref(), Some("iq-capture"));
        assert_eq!(session.listening_duration_ms, Some(20));
        assert_eq!(session.outcome.as_deref(), Some("ended"));
        store
            .create_session_with_metadata(
                "iq-failed",
                "iq_capture_live",
                "rtl_sdr",
                &receiver(),
                50,
                162350000,
                1,
                &serde_json::json!({}),
                &plan,
            )
            .unwrap();
        store
            .mark_started("iq-failed", "rtl_sdr", &receiver(), 51)
            .unwrap();
        store
            .finish_session(
                "iq-failed",
                "failed",
                Some(7),
                60,
                &["rtl_sdr exited before a complete recording".into()],
            )
            .unwrap();
        let failed = store.get_session("iq-failed").unwrap().unwrap();
        assert_eq!(failed.session.outcome.as_deref(), Some("failed"));
        assert_eq!(failed.session.exit_code, Some(7));
        assert_eq!(
            failed.session.diagnostics[0].message,
            "rtl_sdr exited before a complete recording"
        );
        store
            .create_session_with_metadata(
                "iq-stopped",
                "iq_capture_live",
                "rtl_sdr",
                &receiver(),
                70,
                162350000,
                5,
                &serde_json::json!({}),
                &plan,
            )
            .unwrap();
        store
            .mark_started("iq-stopped", "rtl_sdr", &receiver(), 71)
            .unwrap();
        store
            .finish_session(
                "iq-stopped",
                "stopped",
                None,
                72,
                &["capture stopped by user".into()],
            )
            .unwrap();
        drop(store);
        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        let stopped = reopened.get_session("iq-stopped").unwrap().unwrap();
        assert_eq!(stopped.session.outcome.as_deref(), Some("stopped"));
        assert_eq!(stopped.session.capture_id, None);
        assert_eq!(
            stopped.session.diagnostics[0].message,
            "capture stopped by user"
        );
        let connection = Connection::open(&path).unwrap();
        let violations: Vec<(String, String, i64)> = connection
            .prepare("PRAGMA foreign_key_check")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .map(|row| row.unwrap())
            .collect();
        assert!(
            violations.is_empty(),
            "foreign key violations: {violations:?}"
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn restart_reconciles_verified_unlinked_iq_capture_without_deleting_it() {
        let path = temp_path("iq-recovery");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let plan = serde_json::json!({
            "engine": "rtl_sdr", "profileId": "iq_capture_cu8", "profileVersion": 1,
            "frequenciesHz": [162350000], "hopping": false, "dwellSeconds": null,
            "durationSeconds": 1, "sampleRateHz": 1024000, "coverageKind": "fixed_center_frequency",
            "coverageNote": "fixture", "provenanceNote": "fixture"
        });
        store
            .create_session_with_metadata(
                "iq-recover",
                "iq_capture_live",
                "rtl_sdr",
                &receiver(),
                10,
                162350000,
                1,
                &serde_json::json!({}),
                &plan,
            )
            .unwrap();
        store
            .insert_lab_capture(&LabCapture {
                capture_id: "iq-recovered-capture".into(),
                interpretation_key: "iq-recovered-capture".into(),
                title: "fixture".into(),
                source_kind: "imported_real_user_declared".into(),
                source_name: "rtl_sdr live capture iq-recover.cu8".into(),
                data_sha256: "sha".into(),
                data_bytes: 2,
                datatype: "cu8".into(),
                sample_rate_hz: 1024000.0,
                center_frequency_hz: Some(162350000.0),
                sample_count: 1,
                duration_seconds: 0.000001,
                notes: String::new(),
                imported_at_ms: 20,
                integrity: "verified_at_import".into(),
                parameter_corrections: Vec::new(),
            })
            .unwrap();
        drop(store);
        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        let session = reopened.get_session("iq-recover").unwrap().unwrap().session;
        assert_eq!(session.outcome.as_deref(), Some("interrupted"));
        assert_eq!(session.capture_id.as_deref(), Some("iq-recovered-capture"));
        assert_eq!(reopened.list_lab_captures().unwrap().len(), 1);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn fresh_v12_persists_survey_records_and_reopens_cleanly() {
        let path = temp_path("v11-survey-persistence");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let plan = SurveyPlan {
            engine: "rtl_sdr".into(),
            profile_id: "survey_433".into(),
            profile_version: 1,
            start_frequency_hz: 433_000_000,
            end_frequency_hz: 434_000_000,
            center_frequencies_hz: vec![433_500_000],
            sample_rate_hz: 1_024_000,
            dwell_seconds: 2,
            fft_size: 1024,
            detector_version: "fixture-detector".into(),
            coverage_note: "fixture coverage".into(),
            passes: 1,
            estimated_total_seconds: 2,
            grouping_version: "fixture-grouping".into(),
            grouping_parameters: "overlap".into(),
        };
        store
            .create_survey_session(
                "survey-v11",
                &receiver(),
                &plan,
                &serde_json::json!({"fixture": true}),
                10,
            )
            .unwrap();
        store
            .insert_survey_window(
                "survey-v11",
                &SurveyWindow {
                    pass_index: 0,
                    window_index: 0,
                    center_frequency_hz: 433_500_000,
                    coverage_start_hz: 433_000_000,
                    coverage_end_hz: 434_000_000,
                    started_at_ms: 11,
                    ended_at_ms: 13,
                    dwell_seconds: 2,
                    sample_count: 2048,
                    actual_bytes: 4096,
                    status: "complete".into(),
                    diagnostic: None,
                },
            )
            .unwrap();
        store
            .insert_survey_candidate(
                "survey-v11",
                &SurveyCandidate {
                    candidate_id: "candidate-v11".into(),
                    center_frequency_hz: 433_500_000,
                    region_start_hz: 433_450_000,
                    region_end_hz: 433_550_000,
                    relative_level_db: 12.5,
                    prominence_db: 7.0,
                    bin_resolution_hz: 1000.0,
                    window_indices: vec![0],
                    explanation: "fixture candidate".into(),
                    limitations: vec!["fixture data".into()],
                    measurements: vec![crate::discovery::SurveyMeasurement {
                        measurement_id: "measurement-v12".into(),
                        source_candidate_id: "survey-0-0-7".into(),
                        pass_index: 0,
                        window_index: 0,
                        center_frequency_hz: 433_500_000,
                        region_start_hz: 433_450_000,
                        region_end_hz: 433_550_000,
                        relative_level_db: 12.5,
                        prominence_db: 7.0,
                        bin_resolution_hz: 1000.0,
                    }],
                    observed_passes: vec![0],
                    within_requested_range: true,
                },
            )
            .unwrap();
        store
            .finish_survey_session("survey-v11", "empty", 14, &[])
            .unwrap();
        drop(store);

        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        let connection = Connection::open(&path).unwrap();
        let window_count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM survey_windows WHERE run_id = 'survey-v11'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let candidate_count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM survey_candidates WHERE run_id = 'survey-v11'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(window_count, 1);
        assert_eq!(candidate_count, 1);
        assert_eq!(
            reopened
                .get_session("survey-v11")
                .unwrap()
                .unwrap()
                .session
                .outcome
                .as_deref(),
            Some("empty")
        );
        assert_eq!(
            reopened
                .get_session("survey-v11")
                .unwrap()
                .unwrap()
                .survey_candidates[0]
                .measurements
                .len(),
            1
        );
        assert_eq!(
            connection
                .pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            SCHEMA_VERSION
        );
        assert_eq!(
            connection
                .pragma_query_value(None, "integrity_check", |row| row.get::<_, String>(0))
                .unwrap(),
            "ok"
        );
        let mut foreign_keys = connection.prepare("PRAGMA foreign_key_check").unwrap();
        assert!(foreign_keys.query([]).unwrap().next().unwrap().is_none());
        drop(reopened);

        let second = JournalStore::open_for_test(path.clone()).unwrap();
        assert_eq!(second.list_sessions().unwrap().len(), 1);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn v11_survey_schema_upgrades_transactionally_to_v12_columns() {
        let path = temp_path("v11-to-v12-upgrade");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        drop(store);
        let connection = Connection::open(&path).unwrap();
        connection
            .execute("DROP TABLE assistant_message_sources", [])
            .unwrap();
        connection
            .execute_batch("ALTER TABLE survey_windows DROP COLUMN pass_index; ALTER TABLE survey_candidates DROP COLUMN measurements_json; ALTER TABLE survey_candidates DROP COLUMN observed_passes_json; PRAGMA user_version = 11;")
            .unwrap();
        drop(connection);
        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        let connection = Connection::open(&path).unwrap();
        assert_eq!(
            connection
                .pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            SCHEMA_VERSION
        );
        let window_column: i64 = connection.query_row("SELECT COUNT(*) FROM pragma_table_info('survey_windows') WHERE name = 'pass_index'", [], |row| row.get(0)).unwrap();
        let measurement_column: i64 = connection.query_row("SELECT COUNT(*) FROM pragma_table_info('survey_candidates') WHERE name = 'measurements_json'", [], |row| row.get(0)).unwrap();
        assert_eq!(window_column, 1);
        assert_eq!(measurement_column, 1);
        drop(reopened);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn incompatible_v11_survey_schema_rolls_back_without_advancing_version() {
        let path = temp_path("incompatible-v11-survey");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        drop(store);
        let connection = Connection::open(&path).unwrap();
        connection.execute_batch("DROP TABLE survey_windows; CREATE TABLE survey_windows (run_id TEXT PRIMARY KEY); PRAGMA user_version = 11;").unwrap();
        drop(connection);
        let error = JournalStore::open_for_test(path.clone()).unwrap_err();
        assert!(error.contains("survey_windows") && error.contains("incompatible"));
        let connection = Connection::open(&path).unwrap();
        assert_eq!(
            connection
                .pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            11
        );
        let pass_column: i64 = connection.query_row("SELECT COUNT(*) FROM pragma_table_info('survey_windows') WHERE name = 'pass_index'", [], |row| row.get(0)).unwrap();
        assert_eq!(pass_column, 0);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn investigation_entries_and_guide_survive_reopen() {
        let path = temp_path("investigation-reopen");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let id = store
            .create_investigation(&CreateInvestigationRequest {
                title: "Activity near 97.7 MHz".into(),
                description: Some(
                    "Understand the measured region without assuming a station.".into(),
                ),
                frequency_hz: Some(97_700_000),
                range_start_hz: Some(97_000_000),
                range_end_hz: Some(98_000_000),
                identity_status: "unknown".into(),
                evidence: Vec::new(),
            })
            .unwrap();
        store
            .add_research_entry(
                &id,
                &CreateResearchEntryRequest {
                    entry_type: "hypothesis".into(),
                    body: "Possible FM broadcast activity; untested.".into(),
                    hypothesis_status: Some("untested".into()),
                },
            )
            .unwrap();
        let before = store.get_investigation(&id).unwrap().unwrap();
        assert_eq!(before.field_guide_version, "field-guide-2");
        assert_eq!(before.entries.len(), 1);
        drop(store);
        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        let after = reopened.get_investigation(&id).unwrap().unwrap();
        assert_eq!(after.investigation.title, "Activity near 97.7 MHz");
        assert_eq!(
            after.entries[0].hypothesis_status.as_deref(),
            Some("untested")
        );
        assert!(after.field_guide.is_empty());
        let connection = Connection::open(&path).unwrap();
        assert_eq!(
            connection
                .pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            SCHEMA_VERSION
        );
        assert!(
            connection
                .prepare("PRAGMA foreign_key_check")
                .unwrap()
                .query([])
                .unwrap()
                .next()
                .unwrap()
                .is_none()
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn synthetic_capture_cannot_be_investigation_or_specimen_evidence() {
        let path = temp_path("investigation-synthetic-rejection");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let connection = Connection::open(&path).unwrap();
        connection.execute("INSERT INTO lab_captures (capture_id,interpretation_key,title,source_kind,source_name,data_sha256,data_bytes,datatype,sample_rate_hz,center_frequency_hz,sample_count,duration_seconds,notes,imported_at_ms,integrity,parameter_corrections) VALUES ('synthetic','synthetic','demo','generated_synthetic_fixture','fixture','sha',2,'cu8',1,NULL,1,1,'',1,'verified_at_import','[]')", []).unwrap();
        drop(connection);
        let investigation = store
            .create_investigation(&CreateInvestigationRequest {
                title: "No fake evidence".into(),
                description: None,
                frequency_hz: None,
                range_start_hz: None,
                range_end_hz: None,
                identity_status: "unknown".into(),
                evidence: Vec::new(),
            })
            .unwrap();
        let error = store
            .link_investigation_evidence(
                &investigation,
                &[EvidenceInput {
                    source_type: "lab_capture".into(),
                    source_id: "synthetic".into(),
                }],
            )
            .unwrap_err();
        assert!(error.contains("not found") || error.contains("eligible"));
        let error = store
            .create_specimen(&CreateSpecimenRequest {
                name: "Should reject".into(),
                identity_status: "unidentified".into(),
                notes: None,
                classification: None,
                investigation_id: Some(investigation),
                evidence: vec![EvidenceInput {
                    source_type: "lab_capture".into(),
                    source_id: "synthetic".into(),
                }],
            })
            .unwrap_err();
        assert!(error.contains("not eligible"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn research_specimen_preserves_name_identity_investigation_and_evidence_after_reopen() {
        let path = temp_path("specimen-reopen");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let investigation_id = store
            .create_investigation(&CreateInvestigationRequest {
                title: "Activity near 97.7 MHz".into(),
                description: None,
                frequency_hz: Some(97_700_000),
                range_start_hz: None,
                range_end_hz: None,
                identity_status: "unknown".into(),
                evidence: Vec::new(),
            })
            .unwrap();
        let connection = Connection::open(&path).unwrap();
        connection.execute("INSERT INTO lab_captures (capture_id,interpretation_key,title,source_kind,source_name,data_sha256,data_bytes,datatype,sample_rate_hz,center_frequency_hz,sample_count,duration_seconds,notes,imported_at_ms,integrity,parameter_corrections) VALUES ('real-capture','capture','97.7 capture','imported_real_user_declared','capture.cu8','sha',8,'cu8',1024000,97700000,4,0.000004,'',1,'verified_at_import','[]')", []).unwrap();
        drop(connection);
        store
            .create_specimen(&CreateSpecimenRequest {
                name: "Evening band activity".into(),
                identity_status: "tentative".into(),
                notes: Some("Human note".into()),
                classification: None,
                investigation_id: Some(investigation_id.clone()),
                evidence: vec![EvidenceInput {
                    source_type: "lab_capture".into(),
                    source_id: "real-capture".into(),
                }],
            })
            .unwrap();
        drop(store);
        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        let specimens = reopened.list_specimens().unwrap();
        assert_eq!(specimens.len(), 1);
        assert_eq!(specimens[0].name, "Evening band activity");
        assert_eq!(specimens[0].identity_status, "tentative");
        assert_eq!(
            specimens[0].investigation_id.as_deref(),
            Some(investigation_id.as_str())
        );
        assert_eq!(specimens[0].evidence_count, 1);
        let _ = fs::remove_file(path);
    }

    fn guide_evidence(source_type: &str) -> EvidenceReference {
        EvidenceReference {
            source_type: source_type.into(),
            source_id: "evidence-1".into(),
            title: "evidence".into(),
            recorded_at_ms: Some(1),
            frequency_hz: Some(97_700_000.0),
            range_start_hz: None,
            range_end_hz: None,
            summary: "summary".into(),
            quality: "quality".into(),
            available: true,
            journal_run_id: None,
            survey_run_id: None,
            session_outcome: None,
            survey_passes: None,
            survey_completed_windows: None,
            survey_candidate_count: None,
            observed_pass_count: None,
            prominence_db: None,
            capture_datatype: None,
            capture_sample_rate_hz: None,
            capture_duration_seconds: None,
        }
    }

    #[test]
    fn field_guide_empty_survey_requires_completed_windows_and_zero_candidates() {
        let mut evidence = guide_evidence("journal_session");
        evidence.quality = "rf_survey_live".into();
        evidence.session_outcome = Some("completed".into());
        evidence.survey_completed_windows = Some(3);
        evidence.survey_candidate_count = Some(0);
        assert!(
            build_field_guide(&[evidence])
                .iter()
                .any(|card| card.rule_id == "empty-survey")
        );

        let mut incomplete = guide_evidence("journal_session");
        incomplete.quality = "rf_survey_live".into();
        incomplete.session_outcome = Some("failed".into());
        incomplete.survey_completed_windows = Some(3);
        incomplete.survey_candidate_count = Some(0);
        assert!(
            !build_field_guide(&[incomplete])
                .iter()
                .any(|card| card.rule_id == "empty-survey")
        );
    }

    #[test]
    fn field_guide_uses_observed_passes_and_withholds_missing_prominence() {
        let mut candidate = guide_evidence("survey_candidate");
        candidate.prominence_db = Some(8.0);
        candidate.observed_pass_count = Some(3);
        let cards = build_field_guide(&[candidate]);
        assert!(
            cards.iter().any(|card| card.rule_id == "survey-repetition"
                && card.measured.contains("3 survey passes"))
        );
        assert!(
            cards
                .iter()
                .any(|card| card.rule_id == "energy-relative" && card.measured.contains("8.0 dB"))
        );

        let mut incomplete = guide_evidence("survey_candidate");
        incomplete.prominence_db = None;
        let cards = build_field_guide(&[incomplete]);
        assert!(cards.iter().any(|card| card.rule_id == "energy-relative"
            && card.measured.contains("metadata is unavailable")));
        assert!(!cards.iter().any(|card| card.rule_id == "survey-repetition"));

        let mut contradictory = guide_evidence("survey_candidate");
        contradictory.prominence_db = Some(8.0);
        contradictory.survey_passes = Some(3);
        contradictory.observed_pass_count = Some(1);
        assert!(
            !build_field_guide(&[contradictory])
                .iter()
                .any(|card| card.rule_id == "survey-repetition")
        );
    }

    #[test]
    fn field_guide_does_not_turn_unavailable_empty_evidence_into_a_result() {
        let mut empty = guide_evidence("journal_session");
        empty.quality = "rf_survey_live".into();
        empty.session_outcome = Some("completed".into());
        empty.survey_completed_windows = Some(2);
        empty.survey_candidate_count = Some(0);
        empty.available = false;
        let mut candidate = guide_evidence("survey_candidate");
        candidate.prominence_db = Some(5.0);
        let cards = build_field_guide(&[empty, candidate]);
        assert!(!cards.iter().any(|card| card.rule_id == "empty-survey"));
        assert!(cards.iter().any(|card| card.rule_id == "energy-relative"));
    }

    #[test]
    fn research_summary_cites_measured_fields_and_deduplicates_capture_interpretation() {
        let mut candidate = guide_evidence("survey_candidate");
        candidate.source_id = "candidate-97".into();
        candidate.prominence_db = Some(8.0);
        candidate.observed_pass_count = Some(3);
        let mut first_capture = guide_evidence("lab_capture");
        first_capture.source_id = "capture-1".into();
        first_capture.capture_datatype = Some("cu8".into());
        first_capture.capture_sample_rate_hz = Some(1_024_000.0);
        first_capture.capture_duration_seconds = Some(1.0);
        let mut second_capture = first_capture.clone();
        second_capture.source_id = "capture-2".into();

        let summary = build_research_summary(&[candidate, first_capture, second_capture]);
        let candidate_fact = summary
            .measured_facts
            .iter()
            .find(|item| item.item_id == "candidate:candidate-97")
            .unwrap();
        assert!(candidate_fact.statement.contains("97.700000 MHz"));
        assert!(candidate_fact.statement.contains("8.0 dB"));
        assert_eq!(candidate_fact.citations[0].source_id, "candidate-97");
        assert!(candidate_fact.fields.contains(&"prominenceDb".into()));
        assert_eq!(
            summary
                .interpretations
                .iter()
                .filter(|item| item.item_id == "capture-replay")
                .count(),
            1
        );
        let capture_interpretation = summary
            .interpretations
            .iter()
            .find(|item| item.item_id == "capture-replay")
            .unwrap();
        assert_eq!(capture_interpretation.citations.len(), 2);
    }

    #[test]
    fn research_summary_preserves_unknowns_unavailable_sources_and_real_conflicts() {
        let mut candidate = guide_evidence("survey_candidate");
        candidate.source_id = "candidate-433".into();
        candidate.range_start_hz = Some(434_000_000);
        candidate.range_end_hz = Some(433_000_000);
        candidate.observed_pass_count = Some(4);
        candidate.survey_passes = Some(3);
        let mut unavailable = guide_evidence("lab_capture");
        unavailable.source_id = "missing-capture".into();
        unavailable.available = false;

        let summary = build_research_summary(&[candidate, unavailable]);
        assert!(
            summary
                .unknowns
                .iter()
                .any(|item| item.reason.as_deref() == Some("unavailable_source"))
        );
        assert!(
            summary
                .unknowns
                .iter()
                .any(|item| item.item_id == "protocol-unknown")
        );
        assert!(
            summary
                .conflicts
                .iter()
                .any(|item| item.field == "rangeStartHz/rangeEndHz")
        );
        assert!(
            summary
                .conflicts
                .iter()
                .any(|item| item.field == "observedPassCount/surveyPasses")
        );
        assert_eq!(summary.available_evidence_count, 1);
        assert_eq!(summary.unavailable_evidence_count, 1);
    }

    #[test]
    fn research_summary_reports_missing_capture_metadata_without_inference() {
        let mut capture = guide_evidence("lab_capture");
        capture.source_id = "capture-incomplete".into();
        capture.capture_datatype = None;
        capture.capture_sample_rate_hz = None;
        capture.capture_duration_seconds = None;
        let summary = build_research_summary(&[capture]);
        let measured = summary
            .measured_facts
            .iter()
            .find(|item| item.item_id == "capture-group:0")
            .unwrap();
        assert!(measured.values.is_empty());
        assert!(
            summary
                .unknowns
                .iter()
                .any(|item| item.reason.as_deref() == Some("missing_field")
                    && item.title == "Capture metadata is incomplete")
        );
    }

    #[test]
    fn experiment_plan_and_user_outcome_survive_reopen_without_fake_evidence() {
        let path = temp_path("experiment-reopen");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let investigation_id = store
            .create_investigation(&CreateInvestigationRequest {
                title: "Unidentified 433 MHz activity".into(),
                description: None,
                frequency_hz: Some(433_920_000),
                range_start_hz: None,
                range_end_hz: None,
                identity_status: "unknown".into(),
                evidence: Vec::new(),
            })
            .unwrap();
        let experiment_id = store
            .create_experiment(
                &investigation_id,
                &CreateExperimentRequest {
                    template_id: Some("repeat-bounded-survey".into()),
                    template_version: Some(1),
                    question: "Does activity vary between bounded visits?".into(),
                    purpose: "Reduce uncertainty about recorded recurrence.".into(),
                    method: "Review or repeat the existing bounded survey workflow.".into(),
                    expected_observations: "Visits may differ within their observed windows."
                        .into(),
                    limitations: "A difference cannot identify a transmitter.".into(),
                    notes: "User settings to review before starting.".into(),
                    planned_settings: serde_json::json!({"passes": 2}),
                    evidence: Vec::new(),
                },
            )
            .unwrap();
        assert!(
            store
                .record_experiment_outcome(
                    &experiment_id,
                    &RecordExperimentOutcomeRequest {
                        status: "completed".into(),
                        summary:
                            "Completed the planning review without collecting a new recording."
                                .into(),
                        evidence_state: "none".into(),
                        evidence: Vec::new()
                    }
                )
                .is_err()
        );
        store
            .record_experiment_outcome(
                &experiment_id,
                &RecordExperimentOutcomeRequest {
                    status: "in_progress".into(),
                    summary: "Started manually; no acquisition was started by the plan.".into(),
                    evidence_state: "none".into(),
                    evidence: Vec::new(),
                },
            )
            .unwrap();
        store.record_experiment_outcome(&experiment_id, &RecordExperimentOutcomeRequest { status: "completed".into(), summary: "User marked the bounded work complete; intended RF observation was not confirmed.".into(), evidence_state: "none".into(), evidence: Vec::new() }).unwrap();
        drop(store);
        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        let detail = reopened
            .get_investigation(&investigation_id)
            .unwrap()
            .unwrap();
        assert_eq!(detail.experiments.len(), 1);
        assert_eq!(detail.experiments[0].status, "completed");
        assert_eq!(detail.experiments[0].history.len(), 3);
        assert_eq!(
            detail.experiments[0]
                .outcome
                .as_ref()
                .unwrap()
                .evidence_state,
            "none"
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn experiment_validation_rejects_unknown_templates_and_bad_settings() {
        let request = CreateExperimentRequest {
            template_id: Some("arbitrary-cli".into()),
            template_version: Some(1),
            question: "Question".into(),
            purpose: "Purpose".into(),
            method: "Method".into(),
            expected_observations: "Expected".into(),
            limitations: "Limit".into(),
            notes: String::new(),
            planned_settings: serde_json::json!({}),
            evidence: Vec::new(),
        };
        assert!(
            validate_experiment_request(&request)
                .unwrap_err()
                .contains("template")
        );
        let mut bad = request;
        bad.template_id = None;
        bad.template_version = None;
        bad.planned_settings = serde_json::json!([]);
        assert!(
            validate_experiment_request(&bad)
                .unwrap_err()
                .contains("settings")
        );
        assert!(!valid_experiment_transition("planned", "completed"));
        assert!(valid_experiment_transition("in_progress", "inconclusive"));
    }

    fn valid_experiment_request() -> CreateExperimentRequest {
        CreateExperimentRequest {
            template_id: None,
            template_version: None,
            question: "What bounded question should be investigated next?".into(),
            purpose: "Reduce one documented uncertainty.".into(),
            method: "Review a supported workflow without starting it automatically.".into(),
            expected_observations: "The observations may differ within the recorded coverage."
                .into(),
            limitations: "The result cannot establish a transmitter identity.".into(),
            notes: String::new(),
            planned_settings: serde_json::json!({}),
            evidence: Vec::new(),
        }
    }

    #[test]
    fn experiment_validation_rejects_unknown_template_before_other_invalid_fields() {
        let mut request = valid_experiment_request();
        request.template_id = Some("arbitrary-cli".into());
        request.question.clear();
        let error = validate_experiment_request(&request).unwrap_err();
        assert_eq!(error, "unsupported experiment template");
    }

    #[test]
    fn experiment_validation_rejects_unsupported_template_version() {
        let mut request = valid_experiment_request();
        request.template_id = Some("focused-iq-capture".into());
        request.template_version = Some(2);
        assert_eq!(
            validate_experiment_request(&request).unwrap_err(),
            "supported experiment templates require version 1"
        );
    }

    #[test]
    fn experiment_validation_rejects_non_object_planned_settings() {
        let mut request = valid_experiment_request();
        request.planned_settings = serde_json::json!(["arbitrary", "arguments"]);
        assert_eq!(
            validate_experiment_request(&request).unwrap_err(),
            "planned settings must be an object"
        );
    }

    #[test]
    fn experiment_validation_accepts_manual_plan_without_notes() {
        let request = valid_experiment_request();
        let result = validate_experiment_request(&request);
        assert!(result.is_ok(), "{result:?}");
    }

    #[test]
    fn experiment_validation_accepts_all_reviewed_template_ids_at_version_one() {
        for template_id in [
            "repeat-bounded-survey",
            "overlapping-window-survey",
            "focused-iq-capture",
            "laboratory-replay",
            "before-after-review",
            "manual",
        ] {
            let mut request = valid_experiment_request();
            request.template_id = Some(template_id.into());
            request.template_version = Some(1);
            let result = validate_experiment_request(&request);
            assert!(result.is_ok(), "{template_id}: {result:?}");
        }
    }

    #[test]
    fn experiment_validation_accepts_only_bounded_handoff_settings() {
        let mut request = valid_experiment_request();
        request.template_id = Some("focused-iq-capture".into());
        request.template_version = Some(1);
        request.planned_settings = serde_json::json!({"centerFrequencyHz": 97_700_000, "durationSeconds": 5, "sampleRateHz": 1_024_000});
        assert!(validate_experiment_request(&request).is_ok());
        request.planned_settings = serde_json::json!({"command": "rtl_sdr"});
        assert!(
            validate_experiment_request(&request)
                .unwrap_err()
                .contains("not supported")
        );
        request.planned_settings = serde_json::json!({"durationSeconds": 2});
        assert!(
            validate_experiment_request(&request)
                .unwrap_err()
                .contains("1, 5, or 10")
        );
    }

    #[test]
    fn experiment_validation_still_requires_research_fields() {
        let mut request = valid_experiment_request();
        request.question.clear();
        let result = validate_experiment_request(&request);
        assert_eq!(
            result.unwrap_err(),
            "experiment question must be between 1 and 2000 characters"
        );
    }

    #[test]
    fn comparison_uses_authentic_capture_metadata_and_persists_learning() {
        let path = temp_path("comparison-learning");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let investigation_id = store
            .create_investigation(&CreateInvestigationRequest {
                title: "Comparison fixture".into(),
                description: None,
                frequency_hz: Some(97_700_000),
                range_start_hz: None,
                range_end_hz: None,
                identity_status: "unknown".into(),
                evidence: Vec::new(),
            })
            .unwrap();
        let experiment_id = store
            .create_experiment(&investigation_id, &valid_experiment_request())
            .unwrap();
        let connection = Connection::open(&path).unwrap();
        for (id, rate, duration) in [
            ("capture-a", 1_024_000.0, 1.0),
            ("capture-b", 1_024_000.0, 2.0),
        ] {
            connection.execute("INSERT INTO lab_captures (capture_id,interpretation_key,title,source_kind,source_name,data_sha256,data_bytes,datatype,sample_rate_hz,center_frequency_hz,sample_count,duration_seconds,notes,imported_at_ms,integrity,parameter_corrections) VALUES (?1,'capture',?1,'imported_real_user_declared','fixture','sha',8,'cu8',?2,97700000,4,?3,'',1,'verified_at_import','[]')", params![id, rate, duration]).unwrap();
        }
        drop(connection);
        let comparison = store
            .create_experiment_comparison(
                &experiment_id,
                &CreateExperimentComparisonRequest {
                    baseline: EvidenceInput {
                        source_type: "lab_capture".into(),
                        source_id: "capture-a".into(),
                    },
                    follow_up: EvidenceInput {
                        source_type: "lab_capture".into(),
                        source_id: "capture-b".into(),
                    },
                },
            )
            .unwrap();
        assert_eq!(comparison.assessment, "comparable");
        assert!(
            comparison
                .values
                .iter()
                .any(|value| value.property == "duration_seconds" && value.difference == Some(1.0))
        );
        assert!(
            comparison
                .limitations
                .iter()
                .any(|item| item.contains("durable selected FFT"))
        );
        store
            .save_experiment_learning(
                &comparison.comparison_id,
                &SaveExperimentLearningRequest {
                    question: "Did duration change?".into(),
                    interpretation:
                        "The stored durations differ, but this does not explain the RF cause."
                            .into(),
                    hypothesis_status: "qualified".into(),
                    next_investigation: "Repeat with controlled duration and review saturation."
                        .into(),
                },
            )
            .unwrap();
        drop(store);
        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        let detail = reopened
            .get_investigation(&investigation_id)
            .unwrap()
            .unwrap();
        assert_eq!(detail.experiments[0].comparisons.len(), 1);
        assert_eq!(
            detail.experiments[0].comparisons[0]
                .learning
                .as_ref()
                .unwrap()
                .hypothesis_status,
            "qualified"
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn comparison_rejects_unavailable_or_duplicate_sources() {
        let path = temp_path("comparison-validation");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let investigation_id = store
            .create_investigation(&CreateInvestigationRequest {
                title: "Comparison validation".into(),
                description: None,
                frequency_hz: None,
                range_start_hz: None,
                range_end_hz: None,
                identity_status: "unknown".into(),
                evidence: Vec::new(),
            })
            .unwrap();
        let experiment_id = store
            .create_experiment(&investigation_id, &valid_experiment_request())
            .unwrap();
        let request = CreateExperimentComparisonRequest {
            baseline: EvidenceInput {
                source_type: "lab_capture".into(),
                source_id: "missing".into(),
            },
            follow_up: EvidenceInput {
                source_type: "lab_capture".into(),
                source_id: "missing".into(),
            },
        };
        assert!(
            store
                .create_experiment_comparison(&experiment_id, &request)
                .unwrap_err()
                .contains("different evidence")
        );
        let request = CreateExperimentComparisonRequest {
            baseline: EvidenceInput {
                source_type: "lab_capture".into(),
                source_id: "missing".into(),
            },
            follow_up: EvidenceInput {
                source_type: "lab_capture".into(),
                source_id: "other-missing".into(),
            },
        };
        assert!(
            store
                .create_experiment_comparison(&experiment_id, &request)
                .unwrap_err()
                .contains("available authentic")
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn stale_v13_marker_with_compatible_experiment_tables_is_revalidated_as_v14() {
        let path = temp_path("experiment-stale-version");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        drop(store);
        let connection = Connection::open(&path).unwrap();
        connection
            .execute("DROP TABLE assistant_message_sources", [])
            .unwrap();
        connection.pragma_update(None, "user_version", 13).unwrap();
        drop(connection);
        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        let connection = Connection::open(&path).unwrap();
        assert_eq!(
            connection
                .pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            SCHEMA_VERSION
        );
        assert!(reopened.list_investigations(false).unwrap().is_empty());
        let _ = fs::remove_file(path);
    }

    #[test]
    fn partial_v14_tables_fail_without_advancing_stale_version_marker() {
        let path = temp_path("experiment-partial-schema");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        drop(store);
        let connection = Connection::open(&path).unwrap();
        connection
            .execute("DROP TABLE experiment_outcomes", [])
            .unwrap();
        connection.pragma_update(None, "user_version", 13).unwrap();
        drop(connection);
        let error = JournalStore::open_for_test(path.clone()).unwrap_err();
        assert!(error.contains("partially initialized"));
        let connection = Connection::open(&path).unwrap();
        assert_eq!(
            connection
                .pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))
                .unwrap(),
            13
        );
        let _ = fs::remove_file(path);
    }
}
