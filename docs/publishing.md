[Engine notes](README.md) / [First app](getting-started.md) / [Crates and modules](architecture.md)

# Publishing lil cargos

The eight libraries are still at `0.0.0` and the [workspace](../Rust/Cargo.toml) disables publishing. Use a path dependency or [export the engine](getting-started.md#take-just-the-engine) to try it today. When we publish a version to [crates.io](https://doc.rust-lang.org/cargo/reference/publishing.html), [docs.rs](https://docs.rs/about/builds) builds a reference for that version.

## Read the docs locally

Run `cargo doc --locked --offline --no-deps -p lil-ui --open` from `Rust/` to start with the app API. For the whole engine, run the following on a Mac. It checks every code example marked as a doctest and fails if a public item has no documentation.

```sh
(
    set -- -p lil-geometry -p lil-motion -p lil-actions -p lil-input \
           -p lil-arrange -p lil-scene -p lil-macos -p lil-ui
    cargo test --locked --offline --all-features --doc "$@"
    RUSTDOCFLAGS="-D warnings -D missing_docs" \
        cargo doc --locked --offline --no-deps --all-features "$@"
)
```

Open `target/doc/lil_ui/index.html`. For example, `Ui::custom` shows how a control can use the same input and accessibility behavior as a stock button with its own drawing code.

## Which crates would we publish?

| Library | What an app can use | Direct dependencies |
| --- | --- | --- |
| [lil-geometry](../Rust/engine/lil-geometry/) | Rectangles and hit testing | Standard library |
| [lil-motion](../Rust/engine/lil-motion/) | Interruptible springs and a clock | Standard library |
| [lil-actions](../Rust/engine/lil-actions/) | Typed commands, CLI and optional MCP | Standard library |
| [lil-arrange](../Rust/engine/lil-arrange/) | Rows, columns, grids and virtual lists | `lil-geometry` |
| [lil-input](../Rust/engine/lil-input/) | Focus, keyboard input, presses and drags | `lil-geometry` |
| [lil-scene](../Rust/engine/lil-scene/) | Shapes, text, icons and clips | `lil-geometry` |
| [lil-macos](../Rust/engine/lil-macos/) | AppKit, Core Text, accessibility and Metal | `lil-scene` and macOS |
| [lil-ui](../Rust/engine/lil-ui/) | Controls and a runtime for windows and tests | Actions with MCP, arrange, input, motion, scene and, by default on Mac, macOS |

The [apps](../Rust/apps/) and [multiplexer](../Rust/multiplexer/) stay in the repository. A standalone app can use the generic [accessibility API](../Rust/engine/lil-macos/src/access.rs). Review the older tab and pane entry points before committing to long-term support for them.

## Prepare the first release

1. Check the eight names and account permissions on crates.io. A successful rehearsal can’t reserve names.
2. Choose a version. Review the descriptions, repository link, [license](../LICENSE), examples and files for each crate. Give each a README that makes sense outside this workspace.
3. Keep the workspace default off. In the eight library manifests only, replace `publish.workspace = true` with [`publish = ["crates-io"]`](https://doc.rust-lang.org/cargo/reference/manifest.html#the-publish-field).
4. Add a [version beside each engine path](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#multiple-locations) in `[workspace.dependencies]`. For example, `lil-geometry = { path = "engine/lil-geometry", version = "0.1.0" }`. Local builds keep the path. Published packages use the registry version.
5. Refresh the lockfile with `cargo check --workspace --offline`. Review the changes and run the [standalone checks](experiments/standalone.md) before packaging.

## Check before uploading

Use a clean copy with the release metadata above. Cargo may need the network to check the registry.

```sh
(
    set -- -p lil-geometry -p lil-motion -p lil-actions -p lil-input \
           -p lil-arrange -p lil-scene -p lil-macos -p lil-ui
    cargo package --list --locked "$@"
    cargo publish --dry-run --locked "$@"
)
```

We rehearsed in a temporary engine-only workspace using Cargo 1.98.1 and a placeholder version of `0.1.0`. Cargo packaged and rebuilt all eight libraries. We checked that the archives contained the native sources, the counter and its test. [Dry runs](https://doc.rust-lang.org/cargo/commands/cargo-publish.html#option-cargo-publish---dry-run) skip uploads.

The [macOS package](../Rust/engine/lil-macos/Cargo.toml) requests an Apple Silicon [documentation target](https://docs.rs/about/metadata). Its [build script](../Rust/engine/lil-macos/build.rs) skips the native compiler when docs.rs sets `DOCS_RS`. We checked that path locally. The hosted builder and the registry account still need verification at release time.

## Publish a version

A maintainer with a [verified account](https://doc.rust-lang.org/cargo/reference/publishing.html#before-your-first-publish) can use `cargo login` locally. Keep tokens out of chat and source control. After approving the actual release, run the checked publish command without `--dry-run`. A published version can’t be overwritten. Check every version on crates.io and its build on docs.rs.
