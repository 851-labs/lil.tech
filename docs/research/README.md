[Engine notes](../README.md)

# Research

We’re building a Rust UI engine with no third-party dependencies. These notes follow specific interactions through other frameworks. Each page includes the trade-offs, the experiments we ran and the sources we used.

**On this page**

- [Windows and input](#windows-and-input)

## Windows and input

### [GPUI](gpui.md)

The Rust framework behind Zed. Our prototype uses it for windows, input and drawing on macOS.

### [AppKit](appkit.md)

How macOS routes clicks, keyboard events and text input to the right view in a window.

### [Makepad](makepad.md)

A Rust UI framework with its own macOS backend, Metal renderer and tiling window manager.

### [Dear ImGui](dear-imgui.md)

An immediate-mode UI library in C++. It uses stable IDs to remember which control you pressed between frames.

### [AccessKit](accesskit.md)

How a custom renderer can tell a screen reader which tabs exist, where they are and which one is selected.
