#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod action_registry;
mod app;
mod dialog;
mod diff_view;
mod history_view;
mod icons;
mod motion;
mod popup_list;
mod refresh;
mod settings_registry;
mod settings_view;
mod text_input;
mod theme;
mod tooltips;
mod ui_kit;

use app::OxideGitApp;
use gpui::{prelude::*, point, px, size, App, Bounds, WindowBounds, WindowOptions};
use gpui_platform::application;
use icons::OxideIcons;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

fn instance_port_file() -> PathBuf {
    oxide_core::config::AppConfig::config_path()
        .parent()
        .map(|p| p.join("instance.port"))
        .unwrap_or_else(|| std::env::temp_dir().join("oxide-git-instance.port"))
}

fn try_forward_to_running_instance(repo_arg: Option<&PathBuf>) -> bool {
    let port_file = instance_port_file();
    let Ok(s) = std::fs::read_to_string(&port_file) else { return false };
    let Ok(port) = s.trim().parse::<u16>() else { return false };
    let Ok(mut stream) = TcpStream::connect_timeout(
        &format!("127.0.0.1:{port}").parse().unwrap(),
        Duration::from_millis(120),
    ) else {
        return false;
    };
    let msg = repo_arg
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "FOCUS".to_string());
    let _ = stream.write_all(msg.as_bytes());
    let _ = stream.flush();
    true
}

fn start_single_instance_listener(tx: std::sync::mpsc::Sender<PathBuf>) {
    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else { return };
    let Ok(addr) = listener.local_addr() else { return };
    let port_file = instance_port_file();
    if let Some(dir) = port_file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&port_file, addr.port().to_string());
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let mut buf = String::new();
            let mut c = conn;
            let _ = c.set_read_timeout(Some(Duration::from_millis(200)));
            let _ = c.read_to_string(&mut buf);
            let trimmed = buf.trim();
            if !trimmed.is_empty() && trimmed != "FOCUS" {
                let p = PathBuf::from(trimmed);
                if p.exists() {
                    let _ = tx.send(p);
                }
            }
        }
    });
}

fn main() {
    let initial_repo = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .and_then(|p| p.canonicalize().ok().or(Some(p)))
        .filter(|p| p.exists());

    let cfg = oxide_core::config::AppConfig::load();
    let skip_single = cfg!(debug_assertions)
        && (std::env::var_os("OXIDE_PREVIEW_AFTER_MERGE").is_some()
            || std::env::var_os("OXIDE_PREVIEW_DIALOG").is_some()
            || std::env::var_os("OXIDE_PREVIEW_SETTINGS").is_some());
    if cfg.single_instance && !skip_single && try_forward_to_running_instance(initial_repo.as_ref()) {
        return;
    }
    let ipc_rx = if cfg.single_instance && !skip_single {
        let (tx, rx) = std::sync::mpsc::channel();
        start_single_instance_listener(tx);
        Some(rx)
    } else {
        None
    };

    application()
        .with_assets(OxideIcons)
        .run(move |cx: &mut App| {
            let w = cfg.window_width.clamp(780.0, 2560.0);
            let h = cfg.window_height.clamp(560.0, 1600.0);
            let bounds = match (cfg.window_x, cfg.window_y) {
                (Some(x), Some(y)) if (-400.0..=3800.0).contains(&x) && (-200.0..=2100.0).contains(&y) => {
                    Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
                }
                _ => Bounds::centered(None, size(px(w), px(h)), cx),
            };
            let initial_repo = initial_repo.clone();
            let ipc_rx = ipc_rx.map(|r| std::sync::Arc::new(std::sync::Mutex::new(r)));
            let app_cfg = cfg.clone();
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(gpui::TitlebarOptions {
                        title: Some("OxideGit".into()),
                        appears_transparent: true,
                        traffic_light_position: None,
                    }),
                    ..Default::default()
                },
                move |window, cx| {
                    window.set_window_title("OxideGit");
                    cx.new(|cx| OxideGitApp::new(app_cfg, initial_repo, ipc_rx, cx))
                },
            )
            .detach_and_log_err(cx);
        });
}
