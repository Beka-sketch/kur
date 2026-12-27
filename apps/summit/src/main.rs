use std::{ffi::{c_char, CString}, path::PathBuf};

extern "C" {
    fn summit_window(url: *const c_char) -> i32;
}

fn main() -> anyhow::Result<()> {
    // The packaged app must always use its compiled frontend.
    std::env::remove_var("KUR_UI_DIR");
    let home = std::env::var_os("HOME").ok_or_else(|| anyhow::anyhow!("HOME is unset"))?;
    let dir = PathBuf::from(home).join(".local/share/summit-preview");
    let rt = tokio::runtime::Runtime::new()?;
    let socket = rt.block_on(tokio::net::TcpListener::bind(("127.0.0.1", 0)))?;
    let url = CString::new(format!("http://{}/", socket.local_addr()?))?;
    let server = rt.spawn(kur_server::packaged_server(dir, socket, include_str!("../app.toml")));
    // SAFETY: GTK runs on the main thread. The C string outlives the window.
    anyhow::ensure!(unsafe { summit_window(url.as_ptr()) } == 0, "Cannot open display");
    if server.is_finished() { rt.block_on(server)??; }
    Ok(())
}
