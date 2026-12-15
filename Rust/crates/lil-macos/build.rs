//! Compile the small Objective-C adapter with the same SDK as the Rust target.
//! Metal compiles the shader source at runtime.

use std::{env, path::PathBuf, process::Command};

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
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

    let object = out.join("metal.o");
    let status = Command::new("xcrun")
        .args(["--sdk", "macosx", "clang", "-target", &target])
        .args(["-fobjc-arc", "-Wall", "-Wextra", "-O2", "-c"])
        .arg("native/metal.m")
        .arg("-o")
        .arg(&object)
        .status()
        .expect("run the macOS compiler");
    assert!(status.success(), "could not compile native/metal.m");
    archive.arg(object);
    assert!(
        archive.status().expect("run libtool").success(),
        "could not archive native objects"
    );
    println!("cargo::rustc-link-search=native={}", out.display());
    println!("cargo::rustc-link-lib=static=lil_macos");
    for name in ["Foundation", "Metal", "QuartzCore"] {
        println!("cargo::rustc-link-lib=framework={name}");
    }
    println!("cargo::rustc-link-lib=objc");
}
