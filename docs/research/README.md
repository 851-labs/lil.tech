[Engine notes](../README.md)

# Research

We’re building a Rust UI engine with no third-party dependencies. These notes follow specific interactions through other frameworks. Each page includes the trade-offs, the experiments we ran and the sources we used.

**On this page**

- [Windows and input](#windows-and-input)
- [Animation and gestures](#animation-and-gestures)
- [Layout and text](#layout-and-text)
- [Drawing and scheduling](#drawing-and-scheduling)

## Windows and input

### [GPUI](gpui.md)

The Rust framework behind Zed. We used it for the first prototype before writing our own window and renderer.

### [AppKit](appkit.md)

How macOS routes clicks, keyboard events and text input to the right view in a window.

### [Makepad](makepad.md)

A Rust UI framework with its own macOS backend, Metal renderer and tiling window manager.

### [Dear ImGui](dear-imgui.md)

An immediate-mode UI library in C++. It uses stable IDs to remember which control you pressed between frames.

### [AccessKit](accesskit.md)

How a custom renderer can tell a screen reader which tabs exist, where they are and which one is selected.

## Animation and gestures

### [Rune](rune.md)

A Rust UI framework that keeps track of an element’s position and velocity between view updates.

### [Chenguini](chenguini.md)

Cheng Lou’s notes and demos on springs, drag gestures, scrolling and when to draw the next frame.

### [Handwired](handwired.md)

Cheng Lou’s window manager demo. We tried its approach to timing when a pane closes halfway through opening.

### [SwiftUI](swiftui.md)

How SwiftUI tracks state, decides which views to update and animates changes to their properties.

## Layout and text

### [Clay](clay.md)

A small C layout library that calculates rectangles and returns a list of drawing commands.

### [Pretext](pretext.md)

A JavaScript library that measures text ahead of time so it can wrap a paragraph at many different widths.

### [Jetpack Compose](jetpack-compose.md)

How Android’s declarative UI framework separates measuring a tab, placing it on screen and drawing it.

## Drawing and scheduling

### [Flutter](flutter.md)

How Flutter can redraw a moving focus ring without repainting the text underneath it.

### [Vello](vello.md)

A Rust renderer for vector graphics. We looked at how it draws edges, rounded corners and overlapping translucent shapes.

### [Coffee](coffee.md)

A macOS UI framework written in Rust. Its authors report using no external crates. We tried calling Core Text directly from Rust.

### [Destiny](destiny.md)

Bungie’s approach to scheduling work across CPU cores and sharing data between frames in the original Destiny.
