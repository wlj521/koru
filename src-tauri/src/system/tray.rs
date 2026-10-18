use tauri::{
    image::Image,
    menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Runtime,
};

use crate::{pause_all_downloads, AppState};

fn load_tray_icon<R: Runtime>(app: &AppHandle<R>) -> Option<Image<'static>> {
    let resource_dir = app.path().resource_dir().ok()?;
    for name in &[
        "tarui-desktop-48.png",
        "tarui-desktop-32.png",
        "tarui-desktop-16.png",
    ] {
        let path = resource_dir.join("icons").join(name);
        if let Ok(icon) = Image::from_path(&path) {
            return Some(icon);
        }
    }
    None
}

pub fn setup_tray<R: Runtime>(app: &AppHandle<R>) -> Result<(), Box<dyn std::error::Error>> {
    let show = MenuItem::with_id(app, "show", "显示窗口", true, None::<&str>)?;
    let pause_all = MenuItem::with_id(app, "pause_all", "暂停全部", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&show as &dyn IsMenuItem<R>, &pause_all, &separator, &quit],
    )?;

    let mut tray = TrayIconBuilder::with_id("koru-tray")
        .tooltip("Koru")
        .menu(&menu);

    if let Some(icon) = load_tray_icon(app) {
        tray = tray.icon(icon);
    }

    tray.on_menu_event(|app, event| match event.id.as_ref() {
        "show" => {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.set_focus();
            }
        }
        "pause_all" => {
            let state = app.state::<AppState>();
            if let Err(error) = pause_all_downloads(state.inner()) {
                log::error!("pause all downloads from tray failed: {error}");
            }
        }
        // 退出前把运行中的任务置取消并标 paused：进程被直接结束，下载线程不会再有
        // 收尾机会，不在这里落库就会留下永远"下载中"的任务。
        "quit" => {
            let state = app.state::<AppState>();
            if let Err(error) = state.pause_all_running() {
                log::error!("pause downloads before quit failed: {error}");
            }
            app.exit(0);
        }
        _ => {}
    })
    .on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Down,
            ..
        } = event
        {
            let app = tray.app_handle();
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.set_focus();
            }
        }
    })
    .build(app)?;

    Ok(())
}
