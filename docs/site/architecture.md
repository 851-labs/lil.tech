# Architecture

Your `App` owns the data. A `Runtime` keeps the current layout, focus, pointer state and animations. The host supplies timestamps and input, then asks the runtime for a scene to draw.

## Choose a crate

For a [first app](/docs/first-app), depend on `lil-ui`. It re-exports the layout, input, motion, drawing and action APIs. If you only need a spring or a grid, you can use the corresponding crate directly. All eight crates live in `Rust/engine/` and build without third-party Rust dependencies.

| Crate | Responsibility |
| --- | --- |
| [lil-ui](/docs/api/lil-ui) | Connects app callbacks, controls and the runtime to a window or a headless session. |
| [lil-geometry](/docs/api/lil-geometry) | Defines the rectangles shared by layout, drawing and hit testing. |
| [lil-arrange](/docs/api/lil-arrange) | Divides space into rows, columns, grids and virtual lists. |
| [lil-input](/docs/api/lil-input) | Tracks focus, pointer capture, keyboard activation and drags. |
| [lil-actions](/docs/api/lil-actions) | Maps public command names to typed actions for the CLI and MCP. |
| [lil-motion](/docs/api/lil-motion) | Samples springs at supplied timestamps and preserves velocity when targets change. |
| [lil-scene](/docs/api/lil-scene) | Records shapes, text, symbols and clipping in paint order. |
| [lil-macos](/docs/api/lil-macos) | Hosts AppKit windows, native editors, accessibility, Core Text and Metal rendering. |

## Follow a click

Consider the **Add one** button in the [counter](https://github.com/851-labs/lil.tech/blob/main/Rust/engine/lil-ui/examples/counter/main.rs).

1. The host sends a press to `Runtime::input`. The runtime advances [motion](/docs/guides/motion) to the event time and offers the event to `App::event`.
2. The counter leaves the press to the [input system](/docs/guides/input), which remembers the button’s ID. Releasing inside the button activates it. Releasing outside cancels the click.
3. `App::update` receives `Add` and increments the count. The runtime calls `App::view` immediately, so the next event sees the new layout even if the screen hasn’t refreshed yet.

## Draw a frame

At display time, the runtime samples animations and builds a [scene](/docs/guides/drawing) for the canvas. Hover shading can reuse the layout. A resize calls `view` again. The host checks `needs_frame()` to decide whether to schedule another frame.

On [macOS](/docs/guides/macos), a [switch](/docs/components/switch) and its label share one row. Metal draws the label and AppKit positions the switch. The host presents both in the [same Core Animation transaction](https://developer.apple.com/documentation/quartzcore/cametallayer/presentswithtransaction) so they scroll together.

Try this from `Rust/` to inspect one frame without opening a window.

```sh
cargo run --offline --locked -q -p lil-ui --example counter -- \
  --action add --inspect
```

Look for `views=2 frames=1`. The runtime built the initial view, then rebuilt it after `add`. Only the second view reached the [headless](/docs/guides/headless) draw call.

## Trace a native menu action

In [UI Playground](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-ui-playground/src/pages/menus.rs), `Ui::context_menu` associates a region with an owner ID and a list of commands. AppKit presents the [context menu](/docs/components/context-menu). When you choose **Blue**, the host sends the command ID back to the runtime, which dispatches the corresponding action to `App::update`.

A test can read the entries with `runtime.system_controls().menu_entries()` and pass the owner and command IDs to `Runtime::activate_menu`. The runtime ignores a command if it disappeared, became disabled or now belongs to a different owner.
