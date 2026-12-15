// The stdio adapter uses the JSON implementation shipped with macOS.
use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo::rerun-if-changed=src/mcp.m");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "macos" {
        return;
    }

    println!("cargo::rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
    let target = env::var("TARGET").unwrap();
    let minimum = env::var("MACOSX_DEPLOYMENT_TARGET").unwrap_or_else(|_| {
        if target.starts_with("aarch64-") {
            "11.0"
        } else {
            "10.12"
        }
        .into()
    });
    let object = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("mcp.o");
    let mail = u8::from(cfg!(feature = "mail-demo"));
    let status = Command::new("xcrun")
        .args(["--sdk", "macosx", "clang", "-target", &target])
        .arg(format!("-mmacosx-version-min={minimum}"))
        .arg(format!("-DLIL_MAIL_DEMO={mail}"))
        .arg(format!("-DLIL_VERSION=\"{}\"", env!("CARGO_PKG_VERSION")))
        .args(["-fobjc-arc", "-Wall", "-Wextra", "-c", "src/mcp.m", "-o"])
        .arg(&object)
        .status()
        .expect("run the macOS compiler");
    assert!(status.success(), "could not compile the MCP adapter");
    println!("cargo::rustc-link-arg={}", object.display());
    println!("cargo::rustc-link-lib=framework=Foundation");
}
