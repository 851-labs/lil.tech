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
