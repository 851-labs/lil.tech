[Engine notes](README.md) / [Roadmap](roadmap.md) / [Crates](architecture.md)

# Native macOS apps

## Browse controls in UI Playground

To try a component in isolation, run [UI Playground](../Rust/apps/lil-ui-playground/src/main.rs) from the repository root. This opens [Context Menus](https://lil.tech/docs/components/context-menu).

```sh
cd Rust
cargo run --locked --offline -p lil-ui-playground -- --action menus
```

Right-click the target under **Basic actions**, then choose a color. Scroll to **Different menus per trigger**. Choose **Red** on the left and **Square** on the right. Each target keeps its own selection. Click **Copy code** to copy the Rust snippet for that example.

Use Page Up and Page Down to step through examples. To find a specific one, press ⌘F, type `Mixed checkmark` in the sidebar and press Return. Right-click the example. A dash appears beside **All** because only **Red** is checked. Choose **All** to check both colors.

You can also open **Mixed checkmark** directly from `Rust/`.

```sh
cargo run --locked --offline -p lil-ui-playground -- --action menus --action 'case Mixed checkmark'
```

## Try Settings

On a Mac with macOS 14 or later, Xcode and the [pinned Rust toolchain](../Rust/rust-toolchain.toml), run these commands from the repository root.

```sh
cd Rust
cargo run --offline --locked -p lil-settings -- --live-cli
```

1. Settings opens on **General**. Choose **Layout** in the main pane or the sidebar, then turn on **Compact spacing**. The rows move closer together.
2. In the same terminal, enter `status`. Look for `page=Layout` and `compact=true`.
3. Enter `toggle-compact`. The reply should include `compact=false`. Switch back to the window. The same switch should be off and still have focus.

**Rust owns the value. AppKit owns the control.** Clicking the switch and sending a command change the same [preferences](../Rust/apps/lil-settings/src/model.rs). They apply only to this demo. Settings keeps them in memory as you search, navigate and resize. Closing the window discards them.

Use ⌘F to search across sections. `⌘[` and `⌘]` move back and forward through the pages. **Changed Settings** shows values that differ from the defaults. **Reset defaults** restores all preferences, including ones hidden by the current filter.

The [Mac layout](../Rust/apps/lil-settings/src/view/macos.rs) starts at 740 × 552 points. At **620 points wide or more**, it shows a sidebar and a detail pane. Below 620 points, all five settings share one searchable form. Try shrinking the window to its 400 × 500 minimum while a search is active. The search text and focus should survive. **Compact spacing** adjusts row height independently of window width.

## Choose a window layout

The [window builder](../Rust/engine/lil-ui/src/window.rs) offers two ways to use the Mac appearance.

| Method | What the app lays out | Examples |
| --- | --- | --- |
| `.system_style()` | The content below a standard title bar | Calculator, Notes and the spring playground |
| `.unified_titlebar()` | The content and the header behind the title bar. Leave at least 84 × 44 points clear at the top left for the window buttons. Unhandled presses in the top 52 points can drag the window. | Settings, Files and UI Playground |

Both options supply `ui.system_style()` inside `App::view`. Read it there to get the current colors, font sizes, accent, contrast and transparency preferences. The runtime passes Reduce Motion to `App::animate`. A window built without either option retains the original full-size canvas. Headless sessions and `--inspect` use the portable layout.

The app chooses what to draw itself. [`lil-scene`](../Rust/engine/lil-scene/src/lib.rs) describes that drawing in portable commands. [`lil-macos`](../Rust/engine/lil-macos/native/window.m) handles the Objective-C calls and hosts the Metal surface, controls and editor in separate views. Layout and input use points measured from the top left. The window pauses its display link when idle or covered. An appearance change can wake it to redraw.

## Connect controls to actions

Use the [`lil-ui` helpers](../Rust/engine/lil-ui/src/system.rs) from your app’s view. The [Mac adapter](../Rust/engine/lil-ui/src/window/macos/controls.rs) translates their requests into AppKit controls. Keep each ID stable when a row moves. The host updates a control in place and removes it when the view stops requesting it.

- `ui.system_button` takes a labeled `Control::button` and a `ButtonFace`. For an image button, use a face such as `ButtonFace::Symbol("chevron.left")` and a spoken label such as “Back”.
- `ui.system_switch` takes the current value and the action to send when it changes. Clicking the label activates the same switch.
- `ui.segmented` takes an ID, label and action for each segment. Pass the selected ID or `None` for a custom value. Tab visits the group once. The arrow keys change the selection.
- `ui.search` keeps a native search field mounted across focus changes. Handle committed text in `Event::Edit`.
- [`ui.context_menu`](../Rust/engine/lil-ui/src/menu.rs) takes a region and typed commands. Give each action a stable, unique ID. The [menu examples](../Rust/apps/lil-ui-playground/src/pages/menus.rs) cover symbols, checkmarks, mixed and radio states, headers, separators, disabled items and nested submenus.
- `ui.context_item` reuses a visible button’s action and enabled state. Use `ui.context_item_for` with a stable row or document ID when changing the selection should invalidate an open menu.

To copy a snippet, the app queues its text and returns it once from `App::take_clipboard_text`. Only the interactive Mac host writes to the general pasteboard. A headless test can examine the pending text with `Runtime::take_clipboard_text`.

AppKit exposes the native controls to accessibility. The engine supplies accessibility information for the custom rows and labels it draws.

## Scroll controls under a header

Use `ui.with_clip` around the content below the header. Pass each control its full rectangle, even when only a few points are visible. The Mac host clips the parent view so buttons, switches, segmented controls, search fields, glass and images keep their original size. Only the visible area accepts clicks. Fully hidden rows drop out of the layout.

In [UI Playground](../Rust/apps/lil-ui-playground/src/view.rs), a switch and its label share a row. AppKit positions the switch and Metal draws the label. The host presents both changes in the [same Core Animation transaction](https://developer.apple.com/documentation/quartzcore/cametallayer/presentswithtransaction) so they move together as you scroll.

## Draw symbols and use glass

For a decorative symbol inside a custom row, use `ui.symbol`. The [General page](../Rust/apps/lil-settings/src/view/macos/navigation.rs) uses a chevron like this one. The row supplies the accessible name.

```rust
use lil_ui::{Color, Icon, Rect, Symbol, SymbolWeight, Ui};

fn disclosure<A>(ui: &mut Ui<A>, bounds: Rect, color: Color) {
    ui.symbol(
        Symbol::new("chevron.right")
            .weight(SymbolWeight::Bold)
            .fallback(Icon::ChevronRight),
        bounds,
        color,
    );
}
```

Find names in Apple’s [SF Symbols app](https://developer.apple.com/sf-symbols/) and check the [design guidelines](https://developer.apple.com/design/human-interface-guidelines/sf-symbols). On macOS, the [renderer](../Rust/engine/lil-macos/src/atlas.rs) caches a monochrome mask for the requested symbol, size and weight. Metal can change the tint without drawing a new mask. If the installed system lacks the symbol, the [portable icon](../Rust/engine/lil-scene/src/icon.rs) fills the same space. Without a fallback the space stays empty.

The [spring playground](../Rust/apps/lil-playground/src/view/macos.rs) groups its three playback buttons over `Decoration::Glass`. The background lets clicks pass through to the canvas. Keep canvas labels outside the glass because the material sits above Metal. The adapter uses `NSGlassEffectView` when built with a supporting SDK and running on macOS 26 or later. Older systems use a visual effect view. When Reduce Transparency is on, `ui.decorate` returns `false` and the app draws a solid background.

## Try the other apps

| App | What to try |
| --- | --- |
| [Calculator](../Rust/apps/lil-calculator/src/view/macos.rs) | Enter `12 + 3 =` with a mix of keys and clicks. Resize the window and check the wide zero key. |
| [Files](../Rust/apps/lil-files/src/view.rs) | Search the sample library, select a folder, then use its contextual menu. Drag a row to **Pinned here** and sort the list. Real folders are read-only. |
| [Notes](../Rust/apps/lil-notes/src/view/macos.rs) | Select text in the native editor, pin the note and check the selection. Press ⌘N and type immediately. |
| [Spring playground](../Rust/apps/lil-playground/src/view.rs) | Choose **Smooth**, change the duration and watch the preset selection clear. Reverse the puck, drag across the graph and replay at quarter speed. |

The [verification guide](experiments/standalone.md) covers the hidden windows, CLI and MCP comparisons, and light and dark previews. A Mac preview combines Metal drawing with AppKit controls and the document editor. Check glass against a live backdrop, keyboard navigation, VoiceOver, a non-Latin input method, accessibility preferences and display changes [in person](experiments/standalone.md#what-still-needs-a-person).

The Mail experiment runs inside the paused multiplexer and is separate from the standalone apps.

## Future work

The current adapter manages one window and one active document editor. The following work is planned. Each change should have a small example and a regression test before another app depends on it.

| Order | Work | Completion test |
| --- | --- | --- |
| 1 | Window lifecycle | Replace the single active view with per-window state. Open two documents, close either one during animation and route a late wake to the right window. Test sheets, full screen, key-window changes, restoration and quitting. |
| 2 | Menu bar and navigation | Derive menu bar items, shortcuts, enabled state and toolbar validation from actions. Test the responder chain with an editor focused, then customize a toolbar and show or hide a resizable sidebar. |
| 3 | Input and drag and drop | Distinguish trackpad phases, momentum, magnification, pressure and cancellation. Transfer a file URL between windows, preview the drop and cancel without changing the model. |
| 4 | Text and typography | Support multiple mounted editors, system text styles, font changes, spelling and find. Check grapheme boundaries, bidirectional selections, dictation and switching documents mid-composition. |
| 5 | Accessibility | Expose groups, rows, adjustable values, custom actions and live announcements. Navigate a virtual list with VoiceOver, test Full Keyboard Access and check that a focused row survives reordering. |
| 6 | Rendering | Measure input to presentation, drawable stalls, glyph cache growth and idle wakeups on 60 Hz and high-refresh displays. Move a window between scales and color profiles. Compare a small invalidation with a full frame before adding caching. |
| 7 | System services | Add open and save panels, pasteboard formats, drag providers, sharing, Services and notifications as apps need them. Exercise cancellation and permission denial. Request access only for an explicit user operation. |
| 8 | Distribution | Give each sample its own bundle identifier, icon and version. Verify a locally signed bundle launches outside Cargo. Treat Developer ID signing, entitlements, notarization and updates as release work. |

## Apple references

- [AppKit and Liquid Glass](https://developer.apple.com/videos/play/wwdc2025/310/) covers windows, sidebars, controls and search.
- [NSImage symbol configuration](https://developer.apple.com/documentation/appkit/nsimage/symbolconfiguration-swift.class) describes how AppKit sizes and styles system symbols.
- [Layer-backed and layer-hosting views](https://developer.apple.com/documentation/appkit/nsview/wantslayer) explains why the Metal surface gets a dedicated child view.
- [NSGlassEffectView](https://developer.apple.com/documentation/appkit/nsglasseffectview), [NSColor](https://developer.apple.com/documentation/appkit/nscolor) and [NSFont](https://developer.apple.com/documentation/appkit/nsfont) cover materials and appearance.
- [NSSwitch](https://developer.apple.com/documentation/appkit/nsswitch), [NSSegmentedControl](https://developer.apple.com/documentation/appkit/nssegmentedcontrol) and [NSToolbar](https://developer.apple.com/documentation/appkit/nstoolbar) describe the native controls.
