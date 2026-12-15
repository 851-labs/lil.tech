#!/usr/bin/env python3
"""Check dependency boundaries and build a standalone app from the public example."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
APPS = ("calculator", "files", "notes", "playground", "settings")


def check(tmp):
    # Use the pinned compiler even if a system cargo precedes rustup on PATH.
    env = {
        k: v for k, v in os.environ.items()
        if k == "RUSTUP_HOME" or not k.startswith(("CARGO_", "RUST", "GIT_"))
    }
    env.update(CARGO_HOME=str(tmp / "cargo"), RUSTUP_AUTO_INSTALL="0")
    shutil.copy(ROOT / "rust-toolchain.toml", tmp)
    if shutil.which("rustup"):
        binary = subprocess.check_output(["rustup", "which", "cargo"], cwd=tmp, env=env, text=True)
        env["PATH"] = str(Path(binary.strip()).parent) + os.pathsep + env["PATH"]

    def cargo(cwd, *args, capture=False, stdin=None):
        return subprocess.run(
            ["cargo", "--offline", *args], cwd=cwd, env=env, check=True,
            text=True, input=stdin, stdout=subprocess.PIPE if capture else None,
        ).stdout

    # --no-deps retains every declaration, including optional and target-specific edges.
    metadata = json.loads(cargo(ROOT, "metadata", "--format-version=1", "--no-deps", capture=True))
    packages = {Path(p["manifest_path"]).parent: p for p in metadata["packages"]}
    engine = {f.parent for f in ROOT.glob("engine/*/Cargo.toml")}
    apps = {ROOT / "apps" / f"lil-{name}" for name in APPS}
    for path in sorted(engine | apps):
        if path not in packages:
            raise SystemExit(f"Missing workspace package: {path}")
        for dep in packages[path]["dependencies"]:
            if dep["source"] or Path(dep["path"]).resolve() not in engine:
                raise SystemExit(f"{path.name} depends on {dep['name']} outside engine")
    print(f"Checked {len(engine)} engine crates and {len(apps)} apps.", flush=True)

    # An independent workspace contains only engine sources and inherited package fields.
    sdk = tmp / "sdk"
    shutil.copytree(ROOT / "engine", sdk / "engine", ignore=shutil.ignore_patterns("target"))
    manifest = """[workspace]
resolver = "3"
members = ["engine/*"]
[workspace.package]
version = "0.0.0"
edition = "2024"
license = "Apache-2.0"
repository = "https://github.com/851-labs/lil.tech"
publish = false
[workspace.lints.clippy]
[workspace.dependencies]
"""
    for path in sorted(engine):
        manifest += f'{path.name} = {{ path = "engine/{path.name}" }}\n'
    (sdk / "Cargo.toml").write_text(manifest)
    cargo(sdk, "test", "-p", "lil-ui", "--no-default-features")

    # A sibling application has its own manifest, lockfile and build directory.
    app = tmp / "counter"
    shutil.copytree(sdk / "engine/lil-ui/examples/counter", app / "src")
    (app / "Cargo.toml").write_text("""[package]
name = "counter"
version = "0.1.0"
edition = "2024"
[dependencies]
lil-ui = { path = "../sdk/engine/lil-ui" }
""")
    env["CARGO_HOME"] = str(tmp / "counter-home")
    cargo(app, "test")
    reply = cargo(app, "run", "--quiet", "--", "--headless", stdin="add\n", capture=True)
    if json.loads(reply) != {"ok": True, "status": "1"}:
        raise SystemExit(f"Unexpected counter reply: {reply}")
    print("Standalone counter passed.")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="lil-standalone-") as directory:
        check(Path(directory))
