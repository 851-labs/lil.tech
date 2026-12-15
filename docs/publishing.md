[Engine notes](README.md) / [Crates and modules](architecture.md)

# Publishing lil cargos

[docs.rs](https://docs.rs/about/builds) builds a reference for each library version we publish to [crates.io](https://doc.rust-lang.org/cargo/reference/publishing.html). We can read and test the same Rustdoc comments locally while the APIs are changing.

## Read the docs locally

Run these commands from `Rust/` on a Mac. The first checks the code examples. The second builds the docs and opens them in a browser.

```sh
cargo test --doc --locked --offline --workspace
cargo doc --locked --offline --workspace --no-deps --open
```

The generated files live under `target/doc/`. For example, `target/doc/lil_motion/index.html` shows how to reverse a moving spring.

## Which crates would we publish?

| Library | What an app can use | Depends on |
| --- | --- | --- |
| [lil-geometry](../Rust/engine/lil-geometry/src/lib.rs) | Rectangles and hit testing | Standard library |
| [lil-motion](../Rust/engine/lil-motion/src/lib.rs) | Interruptible springs | Standard library |
| [lil-scene](../Rust/engine/lil-scene/src/lib.rs) | Drawing commands, text and clipping | `lil-geometry` |
| [lil-macos](../Rust/engine/lil-macos/src/lib.rs) | AppKit windows, Core Text and Metal | `lil-scene` and macOS |

I’d keep [lil-app](../Rust/multiplexer/lil-app/), [lil-session](../Rust/multiplexer/lil-session/) and [lil-layout](../Rust/multiplexer/lil-layout/) together as desktop code. A drawing app shouldn’t need to know how our Next Tab shortcut works. [lil-mail](../Rust/apps/lil-mail/) is a sample app. Its source stays in the repo.

Before publishing `lil-macos`, review the [accessibility API](../Rust/engine/lil-macos/src/access.rs). A caller can already draw a window without tabs, but parts of that API still assume the desktop’s tabs and panes.

## Prepare the first release

The [workspace](../Rust/Cargo.toml) has `publish = false`, version `0.0.0` and local paths for dependencies. A rehearsal in a temporary copy used `0.1.0`. We haven’t chosen a release version.

1. Check the [four names](https://crates.io/api/v1/crates?ids%5B%5D=lil-geometry&ids%5B%5D=lil-motion&ids%5B%5D=lil-scene&ids%5B%5D=lil-macos) again. A dry run doesn’t reserve them.
2. Choose a version. Give each library a description, repository URL and a short README with a working example. Check that the [license](../LICENSE) and files we intend to ship are in order.
3. Keep the workspace default off. In each library we intend to release, replace `publish.workspace = true` with [`publish = ["crates-io"]`](https://doc.rust-lang.org/cargo/reference/manifest.html#the-publish-field).
4. Add a [version beside each local path](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#multiple-locations) in `[workspace.dependencies]`. For example, `lil-geometry = { path = "engine/lil-geometry", version = "0.1.0" }`. Local builds keep using the path. Published packages use the registry version.
5. Run `cargo check --workspace --offline` to refresh the lockfile. Review and commit the changes, then inspect the archives and run the checks below.

## Check before uploading

```sh
cargo package --list --locked -p lil-geometry -p lil-motion -p lil-scene -p lil-macos
cargo publish --dry-run --locked -p lil-geometry -p lil-motion -p lil-scene -p lil-macos
```

Cargo 1.98.1 packaged and rebuilt all four together in the rehearsal. [The dry run](https://doc.rust-lang.org/cargo/commands/cargo-publish.html#option-cargo-publish---dry-run) skips uploads. It can’t verify account permissions or the hosted docs.rs build.

The [macOS package](../Rust/engine/lil-macos/Cargo.toml) requests an Apple Silicon [documentation target](https://docs.rs/about/metadata). Its [build script](../Rust/engine/lil-macos/build.rs) skips the native compiler when docs.rs sets `DOCS_RS`. That lets Rustdoc read the public API on a Linux builder without Xcode. Normal app builds still need the Apple SDK.

## Publish a version

Use a [verified crates.io account](https://doc.rust-lang.org/cargo/reference/publishing.html#before-your-first-publish) and authenticate with `cargo login` locally. Keep the token out of chat and source control. When the packages are ready for a public release, run the checked publish command without `--dry-run`. A published version can’t be overwritten. Check each crate’s version on crates.io and its build on docs.rs.
