fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" {
        let out = std::env::var("OUT_DIR").unwrap();
        let arch = if std::env::var("CARGO_CFG_TARGET_ARCH").unwrap() == "aarch64" {
            "arm64"
        } else {
            "x86_64"
        };
        println!("cargo:rerun-if-changed=src/ocr/Vision.swift");
        assert!(std::process::Command::new("xcrun")
            .args([
                "swiftc",
                "-O",
                "-target",
                &format!("{arch}-apple-macosx12.0"),
                "-emit-library",
                "-static",
                "src/ocr/Vision.swift",
                "-o",
                &format!("{out}/libRedanVision.a")
            ])
            .status()
            .unwrap()
            .success());
        println!("cargo:rustc-link-search=native={out}");
        let compiler = std::process::Command::new("xcrun")
            .args(["--find", "swiftc"])
            .output()
            .unwrap();
        let path = std::path::Path::new(std::str::from_utf8(&compiler.stdout).unwrap().trim());
        println!(
            "cargo:rustc-link-search=native={}",
            path.parent()
                .unwrap()
                .parent()
                .unwrap()
                .join("lib/swift/macosx")
                .display()
        );
        println!("cargo:rustc-link-search=native=/usr/lib/swift");
        println!("cargo:rustc-link-lib=static=RedanVision");
        println!("cargo:rustc-link-lib=framework=Vision");
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    }
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=icons/icon.ico");
        tauri_winres::WindowsResource::new()
            .set_icon("icons/icon.ico")
            .compile()
            .unwrap();
    }
}
