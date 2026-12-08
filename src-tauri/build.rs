fn main() {
    // Link MediaPlayer framework for MPRemoteCommandCenter (media key support)
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-lib=framework=MediaPlayer");
    }

    tauri_build::build()
}
