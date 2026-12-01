# AGENTS.md

lil.tech was wound down on 2026-11-25. lil health and lil messages are discontinued: their apps, Swift package, API, sync service and Pixelbook were deleted from this repo, and every deployed service was destroyed, with every account's synced data. The history before that day has the code.

What's left of it is **the site** (`Web/site`): lil.tech's static pages, which say the apps are discontinued, and its small Alchemy stack.

**The next version of lil.tech is being built on [GPUI](https://www.gpui.rs),** in Rust, in `Rust/`. Its first step is there: a window manager (tabs, each divided into panes by splits) where everything that changes is animated and every animation can be interrupted. It's a prototype with stand-in content: nothing runs in a pane yet.

## Workflow

- One focused change per PR, branched off `main`.
- `vp check` must pass before committing. `scripts/` and the pre-commit hook are gone, so nothing runs it for you locally: CI's `check` job does, on every PR.
- A change in `Rust/` must also pass `cargo fmt --all --check`, `cargo clippy --workspace --all-targets` and `cargo test --workspace`, run from `Rust/`. **CI doesn't run them yet:** no workflow builds Rust, so `pr-ok` says nothing about it.
- **GitHub Actions has two workflows:** `.github/workflows/pr.yml` for a pull request, and `main.yml` after a merge. Each starts with a `changes` job (`.github/actions/changes`) that decides whether the site is affected.
  - A PR gets `check` (`vp check`), a preview of the site when it touches it (torn down when the PR closes), then `pr-ok`, which passes when every other job passed or was skipped.
  - **`pr-ok` keeps its name:** the "Protect main" ruleset requires it by name, so renaming it means changing the ruleset too, which only Alexandru does. The ruleset doesn't require branches to be up to date with `main`.
  - A merge deploys the site to staging, then prod. Nothing in `main.yml` is cancelled: deploys queue in the order of the merges.
  - The repo is public. A fork's pull request runs no workflow until a maintainer approves it, and it runs its own copy of the workflows. Never approve a fork's run that changes `.github/`.

## TypeScript (Web/)

- The repo root is a pnpm workspace managed by [Vite+](https://viteplus.dev/guide/), with web projects in `Web/` (the site, `Web/site`). Install the `vp` CLI (`brew install vite-plus`), then run `vp install` at the root.
- Node is pinned in `.node-version`, and pnpm in `package.json`, both at the root.
- Dependency versions live only in the catalog in `pnpm-workspace.yaml`. Packages refer to them as `catalog:`. Add dependencies with `vp add <pkg>@catalog:` after adding them to the catalog, and never install `@latest`.
- `vp check`: format, lint and type check. There are no tests, and the site has no build: its pages are deployed as they are.
- Lint and format settings live only in the root `vite.config.ts`. Vite+ doesn't apply per-package lint or format configs. The formatter ignores everything outside the workspace (`.github/`, `Rust/`, the root's Markdown).
- Vite+'s own docs ship in `node_modules/vite-plus/docs`.

## Rust (Rust/)

- `Rust/` is a Cargo workspace, next to the pnpm one. Run `cargo` from `Rust/`. `Cargo.lock` is committed, and `Rust/target/` is ignored.
- **Run it:** `cargo run -p lil-app` opens the window. `cargo run -p lil-app -- --demo` opens a smaller one and, 4 seconds later, plays a scripted demo of interrupted animations (`crates/lil-app/src/demo.rs`). The first build compiles GPUI and takes several minutes.
- **See it without a screen:** GPUI only draws a window that's visible, so with the Mac's screen locked, or the window covered, nothing moves and a screen recording is a still. `cargo run -p lil-app --features offscreen -- --render | ffmpeg -f image2pipe -c:v pam -framerate 60 -i - -pix_fmt yuv420p demo.mp4` plays the demo in a window that's never shown, and writes each frame out (`crates/lil-app/src/offscreen.rs`). `--render tabs` drags tabs instead, and `--render hold` holds keys down until they repeat: those scenes have a pointer and a keyboard of their own, whose presses, moves and key repeats go into the window as mouse and key events, so they're also how to check anything that needs a mouse or a held key. It shows what's drawn, a sixtieth of a second apart, not how smoothly the app runs: record the screen for that.
- **Only macOS has been tried.** Building needs Xcode, but not its Metal Toolchain component (see `runtime_shaders` below).
- **Toolchain:** Rust 1.98.1, pinned in `Rust/rust-toolchain.toml`. It's the one the pinned Zed release builds with. rustup's `cargo` follows the pin. Homebrew's `rust` formula ignores it and uses its own version.
- **GPUI comes from Zed's repository,** pinned in `Rust/Cargo.toml` to the commit of a stable Zed release (v1.30.2). The `gpui` on crates.io is from October 2025.
  - `gpui` is the framework and `gpui_platform` picks the OS backend. Keep both on the same commit.
  - To update, take the commit of a newer stable Zed tag, and set `rust-toolchain.toml` to that tag's toolchain.
  - `gpui_platform`'s `runtime_shaders` feature compiles GPUI's Metal shaders when the app starts. Without it they're compiled while building, by Xcode's `metal` tool, which is a separate download (`xcodebuild -downloadComponent MetalToolchain`).
  - GPUI's source is the documentation: `~/.cargo/git/checkouts/zed-*/<commit>/crates/gpui`, with examples in `examples/`.
- **Debug builds optimize dependencies** (`opt-level = 2` for everything but the workspace's own crates), because motion is judged by eye and has to hold the display's frame rate.
- **The crates** (`Rust/crates`):
  - `lil-motion`: `Spring`, a value with a velocity and a target.
  - `lil-layout`: the window manager's model and its motion. It doesn't depend on GPUI: a `Workspace` takes operations and time, and gives back rectangles. Its tests run in seconds.
  - `lil-app`: the `lil` binary. `view.rs` draws a `Workspace` with GPUI, and `commands.rs` has every command with its key bindings, in one table.

### The window manager

Its behaviour follows Superlogical's Rex terminal multiplexer: tabs (Rex's windows) hold panes (Rex's blocks) laid out in splits, with split in four directions, close, focus a neighbour, resize, zoom, swap and move.

- **A tab's layout is a tree.** Leaves are panes. A split divides its rectangle among its children, along one axis, by their weights. Splitting a pane along its parent's axis makes it a sibling, not a nested split, so three columns are three children.
- **Everything that moves is a spring** (`lil-motion`), stepped with the spring's closed-form solution, so a step is exact whatever the frame time.
- **Interrupting is giving a spring another target.** Its value and velocity stay, so motion carries on from where it is. Nothing is a tween with a duration, and nothing restarts.
- **The tree is the layout and its motion.** Each child of a split has a `weight` spring and a `presence` spring (0 when it isn't there, 1 when it is), and its size is its share of `weight × presence`. A pane that enters grows from nothing while its siblings make room, one that leaves gives its room back, and the panes tile the tab exactly the whole time.
- **The tree only changes shape when that can't be seen:** a child is dropped once its presence has settled on 0, a split left with one child is replaced by it, and a split is merged into a parent of the same axis once its children are at rest (`Node::normalize`).
- **What has to move at once is made up for.** Swapping or moving panes, switching the active tab and reordering tabs change places immediately. The operation measures what's on screen before and after, and adds the difference to offset springs that run down to zero (`Workspace::edit` and `edit_tabs`). The focus ring and the tab bar's highlight follow their pane and tab the same way. That's only for what's on screen: a tab's panes that are out of view before and after are put in their new place at once, because sliding there would take them across the view behind the active tab. Each tab's focus ring is drawn with that tab's panes, not in a layer over all of them, so it's hidden by whatever hides them.
- **No operation may move anything at once.** The test `no_operation_moves_anything_at_once` runs random operations at random moments and compares what's drawn before and after each one. Add every new operation to its `random_operation`. The exceptions are what's moved by hand, which stays under the pointer: a divider that's dragged, and a tab that's dragged (with the highlight, if it's the active tab).
- **A dragged tab only changes where its pill belongs.** A tab's pill is drawn at its home plus an offset spring. Its home is its place in the tab bar, or under the pointer (within the bar) while it's dragged, so taking hold of a tab and letting go of it are both changes of home that the offset makes up for: the tab can be caught mid-slide, and when it's let go it keeps the speed it was dragged at. A tab it's dragged half way across trades places with it, through the same `edit_tabs` as every other reorder, so the others make way on their springs and nothing else needs to know a drag is going on. A press on a tab selects it at once, and becomes a drag after 4 points (`DRAG_THRESHOLD` in `view.rs`).
- **A held key doesn't outrun the view.** A key repeats up to 30 times a second, and a spring takes about half a second to show one step. Stepping through tabs wraps round, so with every repeat taken the view shows the average of where it's been sent: the middle tab, trembling, with the highlight on it, while the active tab races round. So what a repeat does is per command (`Command::held` in `commands.rs`). Next and previous tab, new tab and close wait until the active tab's panes are more than half way in (`Workspace::shows_active_tab`), and next and previous pane until the focus ring is more than half way onto its pane (`ring_is_on_focused_pane`): the view then passes every tab or pane in turn, about seven tabs a second, and rests on the one that's active when the key comes up. Zoom, slow motion, the demo and go-to-tab run once. Everything else, which runs into an end or adds up, takes every repeat. Separate presses are never held back, however quick. GPUI runs a binding's action before the key event is shown to anyone, so the action only leaves its command for the key-down listener, which knows whether the key is held (`key_asked_for` and `key_went_down` in `view.rs`).
- **Operations use the settled layout,** not the one on screen: focusing a neighbour or resizing works on where panes will be, so keys don't wait for motion.
- **The view has no layout of its own.** Each frame it advances the workspace by the time since the last one, asks for a `Frame`, and puts a `div` at each rectangle. It asks GPUI for another frame only while something is moving.
- With Reduce Motion on (`App::reduce_motion`), every spring lands at once.

## The site

- `Web/site/public` is the whole site: `index.html`, the privacy policy (`privacy/`), the page for people who connected AI agents (`agents/`), `404.html` and `style.css`. Plain HTML, with no build step and no JavaScript.
- **The privacy policy** says what was deleted when the service shut down and what's left on people's devices. Keep it true: nothing in this repo collects anything, so a change that does (analytics, a form, an account) changes the policy first.
- `Web/site/alchemy.run.ts` is its Alchemy stack, `lil-site`: one `Site` Worker that serves `public` from Cloudflare's asset layer, with no Worker code. It's on `lil.tech` in prod, `staging.lil.tech` in staging, and workers.dev elsewhere. Its state lives in Cloudflare (an `alchemy-state-store` Worker in account 851, which other projects share), so every machine and CI share it.
- `public/version.txt` is the commit a deploy serves (`git describe`), written before each deploy by `pnpm run version` and ignored by git. CI's `check-deploy` action waits until a deploy serves it.

### Deploying

- Run Alchemy from `Web/site` (`npx alchemy …`), where it's installed. From anywhere else, `npx` fetches a separate copy that can't find its peer dependencies.
- **Credentials:** once per machine, from `Web/site`, run `ALCHEMY_TUI=1 DO_NOT_TRACK=1 npx alchemy profile edit --add Cloudflare`. Choose OAuth, then **Basic Scopes**, then sign in with a Cloudflare user that's a member of account **851**, and pick that account. Credentials are saved in `~/.alchemy`. Alchemy hides its interactive prompts when it detects a coding agent, and `ALCHEMY_TUI=1` shows them again. Check credentials with `npx alchemy profile show`.
- **Telemetry:** Alchemy reports usage to `otel.alchemy.run` unless `DO_NOT_TRACK=1` is set. Set it in your shell.
- **CI deploys:**
  - Pull requests that touch the site are deployed to a preview stage, `pr-<number>`, on workers.dev. A PR comment links the preview. Closing the PR destroys it; if the teardown fails, the job comments on the PR. Fix the cause and rerun the failed job.
  - Merging to `main` deploys staging, then prod, and waits until each serves the new commit. Running `main.yml` by hand deploys `main` again.
  - CI authenticates with the `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID` repo secrets (token "lil.tech CI (Alchemy deploys)": account 851, zone `lil.tech`).
  - Previews run PR code with that deploy token, and Cloudflare can't limit `Workers Scripts:Edit` to particular Workers. Only branches pushed to this repo get previews (fork PRs get no secrets), so only give push access to people you'd trust with prod.
- **Deploying by hand** (from `Web/site`), rarely needed since CI deploys `main`:
  - `pnpm run deploy:staging` deploys to `staging.lil.tech`, and `pnpm run deploy:prod` to `lil.tech`. Deploy prod from a clean tree.
  - `pnpm run deploy` deploys your personal stage (`live_<user>`), on workers.dev only. `npx alchemy destroy` removes it.
- **Alchemy is in beta and pinned exactly** (`alchemy` in the catalog). Before writing Alchemy code, look resources and APIs up in [alchemy.run/llms.txt](https://alchemy.run/llms.txt) (and `llms-full.txt`). If they disagree with the installed types in `Web/site/node_modules/alchemy`, the installed types win. Don't install third-party Alchemy skills.
- **Logical IDs must be unique in the stack,** across resource types. Alchemy doesn't reject a repeated ID: it returns the existing resource, so the second one is never created. Renaming a deployed resource's ID replaces it, unless you add `.pipe(Alchemy.renamedFrom("OldId"))`, which moves its state to the new ID.
- **A custom domain belongs to one Worker.** Alchemy refuses to attach a hostname another Worker holds, so moving `lil.tech` to another Worker or stack means detaching it from the old one first, and the site is down in between.
- The account's billing and usage notification policies (named `lil: …`, emailed to Alexandru) are account-wide and still in place. Nothing in this repo manages them any more.

### Learning more about Effect

This repository uses the Effect TypeScript library.

Before writing any Effect code, first read `node_modules/effect/AGENTS.md` **completely**, and follow the links in the file when required.

If you need to learn more about particular Effect APIs and concepts that the guide doesn't cover, search through the source code in `node_modules/effect/src`.
