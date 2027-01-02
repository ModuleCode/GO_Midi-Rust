fn main() {
    // The icon resource is only meaningful in native Windows binaries. The
    // build script itself still runs on the Windows host when targeting wasm.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=app.ico");
    println!("cargo:rerun-if-changed=app.rc");
    embed_resource::compile("app.rc", embed_resource::NONE)
        .manifest_optional()
        .expect("embed the application icon resource");
}
