// Kur desktop: runs the same local server as `kur serve` and shows it in a native window.
// One binary, no browser, no hosting. Data lives in ~/Kur/<project> (or the folder passed as arg).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::net::TcpListener;
use std::path::PathBuf;

fn project_dir() -> PathBuf {
    if let Some(arg) = std::env::args().nth(1) {
        return PathBuf::from(arg);
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap_or_default();
    PathBuf::from(home).join("Kur").join("my-app")
}

fn main() {
    let dir = project_dir();
    std::fs::create_dir_all(&dir).expect("can't create project folder");

    // Pick a free port, start the server on a background runtime.
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let server_dir = dir.clone();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async move {
            if let Err(e) = kur_server::serve(server_dir, ([127, 0, 0, 1], port).into()).await {
                eprintln!("kur server stopped: {e}");
            }
        });
    });
    // Wait until it accepts connections.
    for _ in 0..50 {
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }

    tauri::Builder::default()
        .setup(move |app| {
            let url = format!("http://127.0.0.1:{port}/").parse().unwrap();
            tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::External(url))
                .title("Kur")
                .inner_size(1200.0, 800.0)
                .min_inner_size(380.0, 600.0)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Kur");
}
