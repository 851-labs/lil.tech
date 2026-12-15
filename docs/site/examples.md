# Example apps

Explore six Rust apps. Try components in UI Playground or record motion in the spring playground.

From the repository root, enter the Rust workspace.

```sh
cd Rust
```

These commands open [macOS windows](/docs/guides/macos). **Closing the window discards changes**, including notes and pins. For [headless mode](/docs/guides/headless), use `-- --headless` after the package name and enter `list` to discover actions.

## UI Playground

Each live example includes a Rust snippet. Open the menu gallery at **Checkbox items**.

```sh
cargo run --offline --locked -p lil-ui-playground -- \
  --action menus --action 'case Checkbox items'
```

Right-click the target and choose **Bold**, then repeat with **Italic**. Both stay checked. Each `.checked()` call reads a separate flag. Click **Copy code** to reuse the snippet.

Scroll through the examples or use Page Up and Page Down. Press ⌘F to search the sidebar by component or example name.

| Sidebar group | Component guides |
| --- | --- |
| Controls | [Buttons](/docs/components/button), [Switches](/docs/components/switch), [Segmented Control](/docs/components/segmented-control), [Context Menus](/docs/components/context-menu), [Custom Controls](/docs/components/custom) |
| Text input | [Text Fields](/docs/components/text-field), [Search](/docs/components/search), [Text Editor](/docs/components/editor) |
| Appearance | [Symbols](/docs/components/symbols), [Colors](/docs/components/colors), [Typography](/docs/components/typography), [Glass](/docs/components/glass), [Window](/docs/components/window) |

## Spring playground

```sh
cargo run --offline --locked -p lil-playground
```

Click **Reverse**, catch the moving puck and throw it back. Choose **Replay at ¼×** and drag across the graph to inspect the velocity at release. The [recording code](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-playground/src/motion.rs) uses that velocity to start the next [spring](/docs/guides/motion). With reduced motion enabled, the puck jumps straight to its target and replay is unavailable.

## Calculator

```sh
cargo run --offline --locked -p lil-calculator
```

Type `0.1+0.2` and click **=**. The display reads `0.3`. Press Return to repeat the addition and get `0.5`. The keypad and keyboard share the [calculator model](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-calculator/src/model.rs), which remembers the last operation and its right operand.

## Settings

```sh
cargo run --offline --locked -p lil-settings
```

Press ⌘F, search for `compact` and turn on **Compact spacing**. Open **Changed Settings** to find the same [switch](/docs/components/switch). Turn it off and the row disappears. The [filter](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-settings/src/model.rs) keeps only preferences that differ from their defaults.

## Files

```sh
cargo run --offline --locked -p lil-files
```

Drag a row into **Pinned here**, sort by **Size**, then click the pin. It brings the same entry back into view even if its position changed. The [browser](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-files/src/browser.rs) starts with 100,000 generated entries. Its [virtual list](/docs/guides/layout) builds the visible rows and up to one extra row on each side.

To browse the engine directory read-only, close Files and run it again with a path.

```sh
cargo run --offline --locked -p lil-files -- --directory ./engine
```

## Notes

```sh
cargo run --offline --locked -p lil-notes
```

Press ⌘N and type a long sentence. Select a few words, then narrow the window until the selection wraps. The native [editor](/docs/components/editor) manages selection and undo. The [notebook model](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-notes/src/model.rs) tracks each document’s ID and revision so it can reject stale [agent edits](/docs/guides/agents).
