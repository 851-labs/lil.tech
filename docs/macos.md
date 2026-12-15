[Engine notes](README.md) / [Roadmap](roadmap.md) / [Crates](architecture.md)

# Native macOS apps

Start with Settings. Click **Compact spacing**, then run `toggle-compact` from the live CLI. The same switch should slide back. It should still have keyboard focus. If the model rejects an action, the switch should show the value the app kept.

That small test covers the main design decision. **Rust owns the value. AppKit owns the control.** Each app chooses its layout and which parts to draw itself.

## Where the code goes

| Owner | Example |
| --- | --- |
| App model and commands | Settings stores the current theme. A key, a click and a script can all select Pine. |
| App view | The Mac layout places the three themes in one segmented control. The portable layout can use three buttons. |
| `lil-ui` | Connect a control ID to an action, lay it out, track focus and tell the window which controls are visible. Keep a way to draw without a window. |
| `lil-macos` | Create and update AppKit objects, handle their events, read user preferences and draw the rest of the scene with Metal. |
| `lil-scene` | Describe portable drawing commands. A scene can be rendered without AppKit views. |

Keep the macOS code in one crate. Organize it by window lifecycle, input, rendering, text, controls, appearance, materials, accessibility and system services as each grows. Keep the Objective-C calls behind the existing Rust interface. A backend can be replaced without changing the app model. An app can supply a whole Mac view or share parts of its layout with other platforms.

## First pass through the five apps

### 1. Prepare the window

- [ ] Put the Metal layer in a dedicated child view. Keep the existing editor, controls and materials in sibling views. Route clicks on empty space through to the canvas.
- [ ] Keep coordinates in points, measured from the top left. Test resizing, backing scale changes and title bar dragging. Pause the display link when idle or covered.
- [ ] Use a native title bar where appropriate. Keep the old full-size canvas available to existing callers.
- [ ] Resolve semantic colors, fonts, accent and accessibility preferences for each window. Refresh an idle window when its appearance changes. Check light and dark appearances, Increase Contrast, Reduce Motion and Reduce Transparency.

### 2. Host native controls

- [ ] Keep native views by stable ID. Update frames, labels, enabled state and values in place. Remove hidden controls and reject actions from retired views. Never recreate a text editor on every frame.
- [ ] Add buttons, switches, segmented choices, search, system symbols and context menus. Give each segment an explicit action. Give each icon a spoken name.
- [ ] Synchronize changes from the keyboard, pointer, accessibility, CLI and MCP. A programmatic update must never trigger a second action. Keep focus and selection across a resize. Preserve marked text during input method composition.
- [ ] Expose each control once to accessibility. Use AppKit for native elements and the existing accessibility bridge for custom drawing. Check Tab, Shift-Tab, Space, Return, Escape and disabled controls.
- [ ] Use system materials for sidebars and floating controls. On macOS 26 and later use Liquid Glass where it helps distinguish controls from content. Keep a solid or visual effect fallback for older systems. Avoid drawing a second copy under a native view.

A single Metal surface sits behind the native controls. An app that needs overlapping shapes, transforms or custom clipping can keep those elements together on the canvas. A floating native control should have its own hit target. Its empty surroundings should pass through to the canvas.

### 3. Refactor the apps

| App | Mac view | How to check it |
| --- | --- | --- |
| Settings | Search, a grouped form, a theme selector, switches and reset | Filter while typing, toggle a row that moves, clear the filter and reset. Check the selected theme after a CLI edit. |
| Calculator | Right-aligned display, system typography, a large keypad and a clear pending operator | Enter 12 + 3 = with keys and clicks. Check long values, errors, cancellation and the wide zero at minimum width. |
| Files | Source list, search, navigation, sortable columns, a selection and a contextual menu | Browse the sample directory, drag a pin, filter, sort, reveal and open. Keep the large list virtualized and real folders read-only. |
| Notes | Note list, new and pin actions, a native document editor and quiet word count | Switch notes and type before the next frame. Check undo, composed characters and external revisions. Keep note bodies out of inspection. |
| Playground | Native presets and playback controls around a Metal graph and draggable puck | Reverse while moving, scrub, resize, pause and replay. Verify reduced motion and that a settled window sleeps. |

The Mail experiment runs inside the paused multiplexer. It stays separate from this work.

### 4. Verify the result

- [ ] Run the engine isolation test, the offline workspace tests and all five apps in hidden windows. Compare live CLI and MCP results with the headless model. Exercise native controls in the actual apps.
- [ ] Check minimum and default sizes, both appearances and 1× and 2× output. A Metal-only render cannot show AppKit controls or verify glass. Inspect the assembled window separately.
- [ ] Check a real keyboard, a non-Latin input method, VoiceOver, increased contrast, reduced transparency and two displays. Record any checks that still require a person.

## Work after the first five apps

These are separate changes. Each should have a small example and a regression test before another app depends on it.

| Order | Work | Completion test |
| --- | --- | --- |
| 1 | Window lifecycle | Replace the single active view with per-window state. Open two documents, close either one during animation and route a late wake to the right window. Test sheets, full screen, key-window changes, restoration and quitting. |
| 2 | Menus and navigation | Derive menu items, shortcuts, enabled state and toolbar validation from actions. Test the responder chain with an editor focused, then customize a toolbar and show or hide a resizable sidebar. |
| 3 | Input and drag and drop | Distinguish trackpad phases, momentum, magnification, pressure and cancellation. Transfer a file URL between windows, preview the drop and cancel without changing the model. |
| 4 | Text and typography | Support multiple mounted editors, system text styles, font changes, spelling and find. Check grapheme boundaries, bidirectional selections, dictation and switching documents mid-composition. |
| 5 | Accessibility | Expose groups, rows, adjustable values, custom actions and live announcements. Navigate a virtual list with VoiceOver, test Full Keyboard Access and check that a focused row survives reordering. |
| 6 | Rendering | Measure input to presentation, drawable stalls, glyph cache growth and idle wakeups on 60 Hz and high-refresh displays. Move a window between scales and color profiles. Compare a small invalidation with a full frame before adding caching. |
| 7 | System services | Add open and save panels, pasteboard formats, drag providers, sharing, Services and notifications as apps need them. Exercise cancellation and permission denial. Request access only for an explicit user operation. |
| 8 | Distribution | Give each sample its own bundle identifier, icon and version. Verify a locally signed bundle launches outside Cargo. Treat Developer ID signing, entitlements, notarization and updates as release work. |

## Apple references

- [AppKit and Liquid Glass](https://developer.apple.com/videos/play/wwdc2025/310/) covers windows, sidebars, controls and search.
- [Layer-backed and layer-hosting views](https://developer.apple.com/documentation/appkit/nsview/wantslayer) explains why the Metal surface gets a dedicated child view.
- [NSGlassEffectView](https://developer.apple.com/documentation/appkit/nsglasseffectview), [NSColor](https://developer.apple.com/documentation/appkit/nscolor) and [NSFont](https://developer.apple.com/documentation/appkit/nsfont) cover materials and appearance.
- [NSSwitch](https://developer.apple.com/documentation/appkit/nsswitch), [NSSegmentedControl](https://developer.apple.com/documentation/appkit/nssegmentedcontrol) and [NSToolbar](https://developer.apple.com/documentation/appkit/nstoolbar) describe the native controls.
