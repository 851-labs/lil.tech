[Engine notes](README.md) / [Desktop prototype](engine-plan.md)

# Apps and agents

The [lil desktop](README.md#lil-desktop) manages tabs and panes. An app owns its data and decides what you can do with it. If a mail app already has an archive command, an agent can call it. If you want a new way to filter your inbox, the agent needs access to the code.

We want to support both compiled apps and apps that ship with editable source. Today the [sample inbox](experiments/mail-filter.md) can reload one trusted Rust file. Distributing whole apps through a store is still a proposal.

**On this page**

- [One operation, several interfaces](#one-operation-several-interfaces)
- [Checking the result](#checking-the-result)
- [Editing an installed app](#editing-an-installed-app)
- [Working at the same time](#working-at-the-same-time)
- [What Diri does in Odin](#what-diri-does-in-odin)

## One operation, several interfaces

**The app defines each operation once.** When you click Save Filter, the button calls the same function that an agent or a headless test would call. The app declares the operation’s name, inputs, result and required permission. The host uses that description to generate a CLI command and a [Model Context Protocol (MCP) tool](https://modelcontextprotocol.io/specification/2025-11-25/server/tools).

For example, a mail client might expose three operations.

| Operation | What it does |
| --- | --- |
| `preview_filter` | Returns the matching message IDs without changing the inbox. |
| `save_filter` | Checks the filter’s version and write permission, then returns the new version. |
| `send_message` | Requires a separate grant. A preview gets no access to this action. |

Today the [sample inbox](commands.md#control-the-sample-inbox) exposes three operations. A click, `mail select 4` and the `mail_select` tool all open the same message. An agent can inspect state on demand. Subscribing to changes is still a design question. [Diri](https://github.com/cristicretu/diri/blob/d809808c9e739feead6ab33c74276dc0125dd1a3/diri-odin/src/mcp_diri.odin#L11-L29) has examples of tools for reading a session and splitting a pane.

## Checking the result

Split a pane downward from a shortcut, a menu, the CLI and MCP. Compare the resulting rectangles in a headless test. In Diri’s source the [MCP tool](https://github.com/cristicretu/diri/blob/d809808c9e739feead6ab33c74276dc0125dd1a3/diri-odin/src/mcp_diri.odin#L1002-L1006) accepts `bottom`. The [code receiving the request](https://github.com/cristicretu/diri/blob/d809808c9e739feead6ab33c74276dc0125dd1a3/diri-odin/src/main.odin#L1941-L1962) treats every direction except left as right. The [keyboard path](https://github.com/cristicretu/diri/blob/d809808c9e739feead6ab33c74276dc0125dd1a3/diri-odin/src/main.odin#L5391-L5397) handles down separately. This comparison comes from reading the source.

The [selection tests](../Rust/multiplexer/lil-session/tests/selection.rs) compare a tab click with a call to [`session.select_tab(at, id)`](architecture.md#selecting-a-tab). Reordering the tab preserves its ID. Closing it makes the next call return `TabGone` while the tab is still visible. The [live test](../Rust/multiplexer/lil-app/tests/live.py) uses the [CLI and MCP](commands.md) to check the same behavior in a window. The socket chooses the workspace. A client that can open it has access to every workspace command.

## Editing an installed app

Suppose you’re halfway through a reply and ask your agent to add a filter for unread work mail. The draft, cursor and scroll position should survive the edit. You should see which messages the new rule would include before you save it.

**The store ships the app’s source.** Keep the version you installed and a separate record of your edits. For a new rule, the agent can change the filter definition and preview it immediately. If the editor needs a new kind of filter, rebuild just that part while the old version runs. Try it on fake messages before switching. On a store update, show any conflicts and keep the working version available for undo.

The [mail filter experiment](experiments/mail-filter.md) builds an edited Rust file while you type. The host keeps the selection and draft. A compile error leaves the previous filter in place.

The host owns the window, focus and scroll position. Mail owns your drafts and undo history. Keep credentials in a separate service. An edited app should get only the access you’ve approved for that version. Before running third-party code, restrict the build and the running app with [OS permissions](https://developer.apple.com/documentation/security/app-sandbox). Starting a separate process alone gives us no such guarantee.

## Working at the same time

What if you’re still typing? [Dagda](https://github.com/dagda-framework/dagda/blob/cff31d5c362d35a89eb83bff74ec2bdbb3be0ea8/docs/dev-loop.md#L35-L72) restores focus, caret and scroll by ID on a rebuild. In its [text editing example](https://github.com/dagda-framework/dagda/blob/cff31d5c362d35a89eb83bff74ec2bdbb3be0ea8/examples/composition-conflict/main.odin#L224-L246), an agent can edit a second document while the first has unfinished input. The app asks the agent to retry if it tries to overwrite the text you’re composing.

Try updating a filter as someone types a reply. Check the draft, caret, selected message, scroll position and undo history after the update. If both people and agents edit the same filter, check the version they started with before saving.

## What Diri does in Odin

Diri’s [first version used Rust and GPUI](https://github.com/cristicretu/diri/blob/d809808c9e739feead6ab33c74276dc0125dd1a3/diri-odin/docs/bench.md#L3-L19). Its Odin version has a [single frame callback](https://github.com/cristicretu/diri/blob/d809808c9e739feead6ab33c74276dc0125dd1a3/diri-odin/src/main.odin#L4113-L4127). The platform passes it input events and a buffer for drawing commands. The callback releases temporary memory on return and [reports whether it needs another frame](https://github.com/cristicretu/diri/blob/d809808c9e739feead6ab33c74276dc0125dd1a3/diri-odin/src/platform.h#L243-L257).

Odin’s [custom allocators](https://odin-lang.org/docs/overview/#allocators) and [C interoperability](https://odin-lang.org/docs/overview/#foreign-system) fit that design. The team also had to [fix a leak](https://github.com/cristicretu/diri/blob/d809808c9e739feead6ab33c74276dc0125dd1a3/diri-odin/docs/bench.md#L395-L403) when Apple’s worker threads skipped Odin’s normal cleanup.

On an M4 Max, Diri [reported 70–85 ms](https://github.com/cristicretu/diri/blob/d809808c9e739feead6ab33c74276dc0125dd1a3/diri-odin/docs/bench.md#L42-L58) from process start to handing the first frame to the display. The team changed both the language and the UI framework, so these measurements can’t isolate the effect of the language. For live editing we care about a different interval, from saving the source to seeing the new behavior.
