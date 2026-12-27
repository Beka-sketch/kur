#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

fn project_dir() -> PathBuf {
    if let Some(arg) = std::env::args_os().nth(1).filter(|v| !v.to_string_lossy().starts_with('-')) {
        return PathBuf::from(arg);
    }
    let key = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let home = std::env::var_os(key).expect("missing home directory");
    PathBuf::from(home).join("Kur").join("my-app")
}

fn main() {
    let dir = project_dir();
    std::fs::create_dir_all(&dir).expect("can't create project folder");
    let rt = tokio::runtime::Runtime::new().expect("start runtime");
    let listener = rt.block_on(tokio::net::TcpListener::bind(("127.0.0.1", 0))).expect("bind loopback");
    let addr = listener.local_addr().unwrap();
    rt.spawn(async move {
        if let Err(e) = kur_server::desktop_server(dir, listener).await {
            eprintln!("Kur server stopped: {e}");
        }
    });
    tauri::Builder::default()
        .setup(move |app| {
            let url: tauri::Url = format!("http://{addr}/").parse()?;
            let origin = url.origin();
            tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::External(url))
                .on_navigation(move |target| target.origin() == origin)
                .title("Kur")
                .inner_size(1200.0, 800.0)
                .min_inner_size(380.0, 600.0)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Kur");
}
