//! Compile the small Objective-C adapter with the same SDK as the Rust target.
//! Metal compiles the shader source at runtime.

use std::{env, path::PathBuf, process::Command};

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    // docs.rs cross-compiles the Rust API on Linux without the Apple SDK.
    println!("cargo::rerun-if-env-changed=DOCS_RS");
    if env::var_os("DOCS_RS").is_some() {
        return;
    }
    println!("cargo::rerun-if-changed=native");
    println!("cargo::rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
    let target = env::var("TARGET").unwrap();
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut archive = Command::new("xcrun");
    archive
        .args(["--sdk", "macosx", "libtool", "-static", "-o"])
        .arg(out.join("liblil_macos.a"));

    for name in [
        "access",
        "appearance",
        "controls",
        "editor",
        "field",
        "metal",
        "preview",
        "symbols",
        "watch",
        "window",
    ] {
        let object = out.join(format!("{name}.o"));
        let status = Command::new("xcrun")
            .args(["--sdk", "macosx", "clang", "-target", &target])
            .args(["-fobjc-arc", "-Wall", "-Wextra", "-O2", "-c"])
            .arg(format!("native/{name}.m"))
            .arg("-o")
            .arg(&object)
            .status()
            .expect("run the macOS compiler");
        assert!(status.success(), "could not compile native/{name}.m");
        archive.arg(object);
    }
    assert!(
        archive.status().expect("run libtool").success(),
        "could not archive native objects"
    );
    println!("cargo::rustc-link-search=native={}", out.display());
    println!("cargo::rustc-link-lib=static=lil_macos");
    for name in ["AppKit", "Foundation", "Metal", "QuartzCore"] {
        println!("cargo::rustc-link-lib=framework={name}");
    }
    println!("cargo::rustc-link-lib=objc");
}
