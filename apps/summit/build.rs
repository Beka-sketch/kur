fn main() {
    let webkit = pkg_config::probe_library("webkit2gtk-4.1").expect("Install WebKitGTK 4.1 headers");
    println!("cargo:rerun-if-changed=src/window.c");
    cc::Build::new().file("src/window.c").includes(webkit.include_paths).compile("window");
}
