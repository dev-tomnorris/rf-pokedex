mod assistant;
mod discovery;
mod iq_capture;
mod live_rtl433;
mod receiver_discovery;
mod receiver_ownership;
mod research_context;
mod spectrum_lab;
mod satdump;
mod storage;
mod weather_radio;

use tauri::Manager;

#[cfg(test)]
pub(crate) static TEST_ENV_LOCK: std::sync::OnceLock<std::sync::Mutex<()>> =
    std::sync::OnceLock::new();

pub fn run_preflight_helper() -> i32 {
    live_rtl433::run_preflight_helper()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_local_data_dir()?;
            let journal_path = data_dir.join("journal.sqlite3");
            let journal =
                storage::JournalStore::open(journal_path).map_err(std::io::Error::other)?;
            app.manage(journal.clone());
            app.manage(assistant::AssistantManager::default());
            let ownership = receiver_ownership::ReceiverOwnership::default();
            app.manage(ownership.clone());
            app.manage(live_rtl433::DecoderManager::with_storage_and_ownership(
                journal.clone(),
                ownership.clone(),
            ));
            app.manage(
                weather_radio::WeatherRadioManager::with_storage_and_ownership(journal, ownership),
            );
            let capture_journal = app.state::<storage::JournalStore>().inner().clone();
            app.manage(iq_capture::IqCaptureManager::with_storage_and_ownership(
                capture_journal,
                app.state::<receiver_ownership::ReceiverOwnership>()
                    .inner()
                    .clone(),
            ));
            let survey_journal = app.state::<storage::JournalStore>().inner().clone();
            app.manage(discovery::SurveyManager::with_storage_and_ownership(
                survey_journal,
                app.state::<receiver_ownership::ReceiverOwnership>()
                    .inner()
                    .clone(),
            ));
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
                #[cfg(debug_assertions)]
                {
                    if std::env::var_os("RF_POKEDEX_OPEN_DEVTOOLS").is_some() {
                        if let Some(window) = app.get_webview_window("main") {
                            window.open_devtools();
                        }
                    }
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            receiver_discovery::list_rtl_sdr_receivers,
            live_rtl433::start_live_expedition,
            live_rtl433::preview_exploration_plan,
            live_rtl433::stop_live_expedition,
            weather_radio::start_weather_radio,
            weather_radio::stop_weather_radio,
            weather_radio::get_weather_radio_status,
            iq_capture::start_iq_capture,
            iq_capture::approve_agent_capture,
            iq_capture::stop_iq_capture,
            discovery::start_discovery_survey,
            discovery::stop_discovery_survey,
            storage::list_journal_sessions,
            storage::get_journal_session,
            storage::list_discoveries,
            storage::get_discovery,
            storage::create_discovery,
            storage::update_discovery,
            storage::link_discovery_observations,
            storage::list_investigations,
            storage::get_investigation,
            storage::list_investigation_evidence,
            storage::create_investigation,
            storage::update_investigation,
            storage::archive_investigation,
            storage::add_research_entry,
            storage::link_investigation_evidence,
            storage::create_experiment,
            storage::record_experiment_outcome,
            storage::attach_experiment_evidence,
            storage::create_experiment_comparison,
            storage::save_experiment_learning,
            storage::list_collection_specimens,
            storage::create_collection_specimen,
            assistant::get_assistant_config,
            assistant::save_assistant_config,
            assistant::list_assistant_conversations,
            assistant::get_assistant_conversation,
            assistant::create_assistant_conversation,
            assistant::rename_assistant_conversation,
            assistant::delete_assistant_conversation,
            assistant::list_ollama_models,
            assistant::list_openai_models,
            assistant::test_assistant_connection,
            assistant::send_assistant_message,
            assistant::cancel_assistant_generation,
            research_context::list_assistant_research_tools,
            research_context::get_assistant_research_context,
            research_context::execute_assistant_research_tool,
            research_context::resolve_assistant_citation,
            spectrum_lab::list_lab_captures,
            spectrum_lab::import_iq_recording,
            spectrum_lab::import_iq_files,
            spectrum_lab::open_synthetic_lab_demo,
             spectrum_lab::analyze_lab_capture,
             spectrum_lab::extract_lab_features,
             spectrum_lab::list_lab_feature_analyses,
             spectrum_lab::compare_lab_features,
            spectrum_lab::save_lab_capture_notes,
            spectrum_lab::correct_lab_capture_parameters,
            satdump::import_satdump_directory,
            satdump::list_satdump_imports
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");
    app.run(|app, event| {
        if matches!(event, tauri::RunEvent::Exit) {
            weather_radio::shutdown(&app.state::<weather_radio::WeatherRadioManager>());
            live_rtl433::shutdown(&app.state::<live_rtl433::DecoderManager>());
            iq_capture::shutdown(&app.state::<iq_capture::IqCaptureManager>());
            discovery::shutdown(&app.state::<discovery::SurveyManager>());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;
    use tauri::{
        WebviewUrl, WebviewWindowBuilder,
        ipc::{CallbackFn, InvokeBody},
        test::{INVOKE_KEY, get_ipc_response, mock_builder, mock_context, noop_assets},
        webview::InvokeRequest,
    };

    #[test]
    #[cfg(unix)]
    fn tauri_command_returns_run_id_and_stop_command_releases_fake_decoder() {
        let _env_lock = TEST_ENV_LOCK
            .get_or_init(|| std::sync::Mutex::new(()))
            .lock()
            .unwrap();
        let path =
            std::env::temp_dir().join(format!("rf-pokedex-command-decoder-{}", std::process::id()));
        fs::write(
            &path,
            "#!/bin/sh\nprintf '%s\\n' '{\"model\":\"fake\"}'\nexec sleep 1\n",
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        unsafe {
            std::env::set_var("RF_POKEDEX_TEST_PREFLIGHT", "1");
            std::env::set_var("RF_POKEDEX_TEST_DECODER", &path);
        }
        let app = mock_builder()
            .manage(live_rtl433::DecoderManager::default())
            .invoke_handler(tauri::generate_handler![
                live_rtl433::start_live_expedition,
                live_rtl433::stop_live_expedition
            ])
            .build(mock_context(noop_assets()))
            .unwrap();
        let webview = WebviewWindowBuilder::new(&app, "main", WebviewUrl::default())
            .build()
            .unwrap();
        let receiver = serde_json::json!({
            "index": 0,
            "name": "fake receiver",
            "usb": { "manufacturer": "test", "product": "fake", "serial": "TEST-0001", "read_error": null },
            "identity": { "quality": "unique_serial", "selection_field": "usb_serial", "selection_value": "TEST-0001", "warning": null }
        });
        let response = get_ipc_response(&webview, InvokeRequest {
            cmd: "start_live_expedition".into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: "tauri://localhost".parse().unwrap(),
            body: InvokeBody::Json(serde_json::json!({ "request": { "receiver": receiver }, "channel": "__CHANNEL__:2" })),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        }).unwrap().deserialize::<String>().unwrap();
        assert!(response.starts_with("rtl433-"));
        let stop_response = get_ipc_response(
            &webview,
            InvokeRequest {
                cmd: "stop_live_expedition".into(),
                callback: CallbackFn(2),
                error: CallbackFn(3),
                url: "tauri://localhost".parse().unwrap(),
                body: InvokeBody::default(),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        )
        .unwrap();
        assert!(stop_response.deserialize::<()>().is_ok());
        for _ in 0..50 {
            if !app.state::<live_rtl433::DecoderManager>().is_reserved() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!app.state::<live_rtl433::DecoderManager>().is_reserved());
        unsafe {
            std::env::remove_var("RF_POKEDEX_TEST_PREFLIGHT");
            std::env::remove_var("RF_POKEDEX_TEST_DECODER");
        }
        let _ = fs::remove_file(path);
    }

    #[test]
    #[cfg(unix)]
    fn tauri_journal_commands_round_trip_stopped_fake_expedition() {
        let _env_lock = TEST_ENV_LOCK
            .get_or_init(|| std::sync::Mutex::new(()))
            .lock()
            .unwrap();
        let decoder_path =
            std::env::temp_dir().join(format!("rf-pokedex-journal-decoder-{}", std::process::id()));
        let database_path = std::env::temp_dir().join(format!(
            "rf-pokedex-journal-ipc-{}.sqlite",
            std::process::id()
        ));
        fs::write(
            &decoder_path,
            "#!/bin/sh\nprintf '%s\\n' '{\"model\":\"ipc-fake\",\"unknown\":true}'\nexec sleep 1\n",
        )
        .unwrap();
        fs::set_permissions(&decoder_path, fs::Permissions::from_mode(0o700)).unwrap();
        let journal = storage::JournalStore::open_for_test(database_path.clone()).unwrap();
        unsafe {
            std::env::set_var("RF_POKEDEX_TEST_PREFLIGHT", "1");
            std::env::set_var("RF_POKEDEX_TEST_DECODER", &decoder_path);
        }
        let app = mock_builder()
            .manage(journal.clone())
            .manage(live_rtl433::DecoderManager::with_storage(journal.clone()))
            .invoke_handler(tauri::generate_handler![
                live_rtl433::start_live_expedition,
                live_rtl433::stop_live_expedition,
                storage::list_journal_sessions,
                storage::get_journal_session,
                storage::list_discoveries,
                storage::get_discovery,
                storage::create_discovery,
                storage::update_discovery,
                storage::link_discovery_observations
            ])
            .build(mock_context(noop_assets()))
            .unwrap();
        let webview = WebviewWindowBuilder::new(&app, "main", WebviewUrl::default())
            .build()
            .unwrap();
        let receiver = serde_json::json!({
            "index": 0,
            "name": "IPC fake receiver",
            "usb": { "manufacturer": "test", "product": "IPC fake", "serial": "IPC-0001", "read_error": null },
            "identity": { "quality": "unique_serial", "selection_field": "usb_serial", "selection_value": "IPC-0001", "warning": null }
        });
        let run_id = get_ipc_response(&webview, InvokeRequest {
            cmd: "start_live_expedition".into(),
            callback: CallbackFn(10),
            error: CallbackFn(11),
            url: "tauri://localhost".parse().unwrap(),
            body: InvokeBody::Json(serde_json::json!({ "request": { "receiver": receiver }, "channel": "__CHANNEL__:12" })),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        }).unwrap().deserialize::<String>().unwrap();
        std::thread::sleep(Duration::from_millis(100));
        let stop = get_ipc_response(
            &webview,
            InvokeRequest {
                cmd: "stop_live_expedition".into(),
                callback: CallbackFn(13),
                error: CallbackFn(14),
                url: "tauri://localhost".parse().unwrap(),
                body: InvokeBody::default(),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        )
        .unwrap();
        assert!(stop.deserialize::<()>().is_ok());
        for _ in 0..100 {
            if !app.state::<live_rtl433::DecoderManager>().is_reserved() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!app.state::<live_rtl433::DecoderManager>().is_reserved());

        let sessions = get_ipc_response(
            &webview,
            InvokeRequest {
                cmd: "list_journal_sessions".into(),
                callback: CallbackFn(15),
                error: CallbackFn(16),
                url: "tauri://localhost".parse().unwrap(),
                body: InvokeBody::default(),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        )
        .unwrap()
        .deserialize::<Vec<storage::JournalSession>>()
        .unwrap();
        let session = sessions
            .iter()
            .find(|session| session.run_id == run_id)
            .unwrap();
        assert_eq!(session.outcome.as_deref(), Some("stopped"));
        assert_eq!(session.observation_count, 1);
        assert_eq!(
            session.configured_frequency_hz,
            live_rtl433::CONFIGURED_FREQUENCY_HZ as i64
        );
        assert_eq!(
            session.receiver_snapshot.usb.serial.as_deref(),
            Some("IPC-0001")
        );

        let detail = get_ipc_response(
            &webview,
            InvokeRequest {
                cmd: "get_journal_session".into(),
                callback: CallbackFn(17),
                error: CallbackFn(18),
                url: "tauri://localhost".parse().unwrap(),
                body: InvokeBody::Json(serde_json::json!({ "runId": run_id })),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        )
        .unwrap()
        .deserialize::<Option<storage::JournalSessionDetail>>()
        .unwrap()
        .unwrap();
        assert_eq!(detail.observations.len(), 1);
        assert_eq!(
            detail.observations[0].raw_json,
            r#"{"model":"ipc-fake","unknown":true}"#
        );
        let reopened = storage::JournalStore::open_for_test(database_path.clone()).unwrap();
        let reopened_detail = reopened.get_session(&run_id).unwrap().unwrap();
        assert_eq!(reopened_detail.session.outcome.as_deref(), Some("stopped"));
        assert_eq!(
            reopened_detail.observations[0].raw_json,
            detail.observations[0].raw_json
        );
        unsafe {
            std::env::remove_var("RF_POKEDEX_TEST_PREFLIGHT");
            std::env::remove_var("RF_POKEDEX_TEST_DECODER");
        }
        let _ = fs::remove_file(decoder_path);
        let _ = fs::remove_file(database_path);
    }
}
