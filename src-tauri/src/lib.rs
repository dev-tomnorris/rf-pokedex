mod live_rtl433;
mod receiver_discovery;

use tauri::Manager;

pub fn run_preflight_helper() -> i32 {
    live_rtl433::run_preflight_helper()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .manage(live_rtl433::DecoderManager::default())
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            receiver_discovery::list_rtl_sdr_receivers,
            live_rtl433::start_live_expedition,
            live_rtl433::stop_live_expedition
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");
    app.run(|app, event| {
        if matches!(event, tauri::RunEvent::Exit) {
            live_rtl433::shutdown(&app.state::<live_rtl433::DecoderManager>());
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
        let path =
            std::env::temp_dir().join(format!("rf-pokedex-command-decoder-{}", std::process::id()));
        fs::write(
            &path,
            "#!/bin/sh\nprintf '%s\\n' '{\"model\":\"fake\"}'\nsleep 10\n",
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
}
