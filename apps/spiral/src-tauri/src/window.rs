use tauri::webview::{Color, PageLoadEvent};
use tauri::{Manager, WebviewWindowBuilder};
use tauri_plugin_autostart::ManagerExt;

use crate::boot::BootState;

pub fn open(app: &tauri::AppHandle, boot: &BootState) -> tauri::Result<()> {
    let json = serde_json::to_string(boot)
        .expect("boot state serializes")
        .replace('<', "\\u003c");
    let script = format!("window.__SPIRAL_BOOT__={json};");
    let config = app
        .config()
        .app
        .windows
        .first()
        .cloned()
        .expect("Spiral lists one window");
    WebviewWindowBuilder::from_config(app, &config)?
        .background_color(Color(0x0b, 0x07, 0x06, 0xff))
        .initialization_script(script)
        .on_page_load(|window, payload| {
            if payload.event() == PageLoadEvent::Finished {
                pin_login_item(&window);
            }
        })
        .build()?;
    Ok(())
}

fn pin_login_item(window: &tauri::WebviewWindow) {
    if cfg!(debug_assertions) {
        return;
    }
    let app = window.app_handle();
    let shell = app.state::<crate::shell::Shell>();
    if shell.snapshot().launch_at_login {
        let _ = app.autolaunch().enable();
    }
}
