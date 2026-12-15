# Context menu

On macOS, a context menu offers commands for the item a user right-clicks.

## Usage

```rust
use lil_ui::{Color, MenuItem, Rect, Ui};

pub fn palette(ui: &mut Ui<Color>, area: Rect, current: Color) {
    ui.fill(area, current, 8.);
    let red = MenuItem::new(160, "Red", Color::rgb(0xff3b30));
    let green = MenuItem::new(161, "Green", Color::rgb(0x34c759));
    let blue = MenuItem::new(162, "Blue", Color::rgb(0x007aff));
    ui.context_menu(163, area, [red, green, blue]);
}
```

Pass [`Ui::context_menu`](/docs/api/lil-ui/Ui#method.context_menu) an owner, a rectangle and a list of [menu items](/docs/api/lil-ui/MenuItem). Choosing **Green** sends the green `Color` to `App::update`. Store it in the model and pass it back as `current` on the next draw. The rectangle itself is the trigger, so this works without a button or a system style.

## Try it in UI Playground

From `Rust/`, open the [menu examples](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-ui-playground/src/pages/menus.rs). Right-click or Control-click the first rectangle and choose a color. Open the menu again and press Escape. The color stays the same.

```sh
cargo run --locked --offline -p lil-ui-playground -- --action menus
```

Scroll through the examples, or type **Nested submenus** in the sidebar and press Return to jump there. Right-click the target and choose **Color → Warm → Orange**. To open the same example from the terminal, run

```sh
cargo run --locked --offline -p lil-ui-playground -- --action menus --action 'case Nested submenus'
```

## Owners and command IDs

Give the row or document a stable owner ID, such as the ID of the element under the pointer. Use `0` for a window command.

Each command needs a unique nonzero ID across the view, including disabled commands and commands inside submenus. Two commands can have the same label. Reusing a command ID or sharing one with a visible control causes a panic.

## Symbols

Add a [system symbol](/docs/components/symbols) beside a title with [`.symbol(name)`](/docs/api/lil-ui/MenuItem#method.symbol). Keep the label meaningful on its own. If macOS cannot find the symbol, it still shows the title.

```rust
use lil_ui::{MenuItem, Rect, Ui};

pub fn shape(ui: &mut Ui<&'static str>, area: Rect) {
    let circle = MenuItem::new(2002, "Circle", "circle").symbol("circle");
    let star = MenuItem::new(2003, "Star", "star").symbol("star");
    ui.context_menu(2000, area, [circle, star]);
}
```

## Disabled items

Use [`.enabled(false)`](/docs/api/lil-ui/MenuItem#method.enabled) to keep an unavailable command visible. A locked option can still show a checkmark. In this example, turn off **Lock** to make **Show star** available. Turning the lock back on preserves the choice.

```rust
use lil_ui::{MenuItem, Rect, Ui};

pub fn options(ui: &mut Ui<(bool, bool)>, area: Rect, locked: bool, visible: bool) {
    let lock = MenuItem::new(2013, "Lock", (!locked, visible)).checked(locked);
    let star = MenuItem::new(2012, "Show star", (locked, !visible))
        .checked(visible)
        .enabled(!locked);
    ui.context_menu(2010, area, [lock, star]);
}
```

## Headers and separators

Use [`header`](/docs/api/lil-ui/MenuItem#method.header) for a section title and [`separator`](/docs/api/lil-ui/MenuItem#method.separator) for a dividing line. Neither takes an ID or runs an action. The two entries for 日本語 have different IDs, so the app can tell which section the user chose.

```rust
use lil_ui::{MenuItem, Rect, Ui};

pub fn groups(ui: &mut Ui<&'static str>, area: Rect) {
    let items = [
        MenuItem::header("Favorites"),
        MenuItem::new(2022, "日本語", "favorite-ja"),
        MenuItem::separator(),
        MenuItem::header("All languages"),
        MenuItem::new(2023, "English", "en"),
        MenuItem::new(2024, "日本語", "ja"),
    ];
    ui.context_menu(2020, area, items);
}
```

## Checkbox items

Use [`checked`](/docs/api/lil-ui/MenuItem#method.checked) for options that can be on together. Give each item its current state and an action that changes it. Here the action carries both new values, so toggling **Bold** leaves **Italic** alone.

```rust
use lil_ui::{MenuItem, Rect, Ui};

pub fn format_text(ui: &mut Ui<(bool, bool)>, area: Rect, bold: bool, italic: bool) {
    let b = MenuItem::new(2032, "Bold", (!bold, italic)).checked(bold);
    let i = MenuItem::new(2033, "Italic", (bold, !italic)).checked(italic);
    ui.context_menu(2030, area, [b, i]);
}
```

### Mixed state

Use [`.mixed()`](/docs/api/lil-ui/MenuItem#method.mixed) when only some items are checked. In this example, choosing **All** from a mixed state checks both items. Choosing it again clears both. Try this directly by adding `--action 'case Mixed checkmark'` to the launch command.

```rust
use lil_ui::{MenuItem, Rect, Ui};

pub fn checks(ui: &mut Ui<[bool; 2]>, area: Rect, [a, b]: [bool; 2]) {
    let all = MenuItem::new(2042, "All", [!(a && b); 2]);
    let all = if a == b { all.checked(a) } else { all.mixed() };
    let first = MenuItem::new(2043, "Red", [!a, b]).checked(a);
    let second = MenuItem::new(2044, "Blue", [a, !b]).checked(b);
    ui.context_menu(2040, area, [all, first, second]);
}
```

## Radio items

Derive each [radio indicator](/docs/api/lil-ui/MenuItem#method.radio) from one model value. Storing the selected size in `App::update` keeps the choices mutually exclusive. The indicator alone never changes the model.

```rust
use lil_ui::{MenuItem, Rect, Ui};

pub fn size(ui: &mut Ui<u32>, area: Rect, current: u32) {
    let small = MenuItem::new(2052, "Small", 12).radio(current == 12);
    let medium = MenuItem::new(2053, "Medium", 16).radio(current == 16);
    let large = MenuItem::new(2054, "Large", 20).radio(current == 20);
    ui.context_menu(2050, area, [small, medium, large]);
}
```

## Submenus

Pass items to [`MenuItem::submenu`](/docs/api/lil-ui/MenuItem#method.submenu) to open a child menu. Nest another submenu the same way. In this example **Color** opens two groups, each with its own commands.

```rust
use lil_ui::{MenuItem, Rect, Ui};

pub fn colors(ui: &mut Ui<&'static str>, area: Rect) {
    let red = MenuItem::new(2072, "Red", "red");
    let orange = MenuItem::new(2073, "Orange", "orange");
    let blue = MenuItem::new(2074, "Blue", "blue");
    let green = MenuItem::new(2075, "Green", "green");
    let warm = MenuItem::submenu("Warm", [red, orange]);
    let cool = MenuItem::submenu("Cool", [blue, green]);
    ui.context_menu(2070, area, [MenuItem::submenu("Color", [warm, cool])]);
}
```

### Disabled and empty submenus

Disabling a submenu also disables all its descendants. An empty submenu starts disabled automatically. The child below keeps its checkmark even while disabled.

```rust
use lil_ui::{MenuItem, Rect, Ui};

pub fn unavailable(ui: &mut Ui<bool>, area: Rect) {
    let bold = MenuItem::new(2082, "Bold", false).checked(true);
    let format = MenuItem::submenu("Format", [bold]).enabled(false);
    let recent = MenuItem::submenu("Recent", []);
    ui.context_menu(2080, area, [format, recent]);
}
```

## Multiple triggers

Call `context_menu` once per region. For separate menus, supply different items to each call. To share a setting, give both menus the same model value and action while keeping their command IDs distinct.

```rust
use lil_ui::{MenuItem, Rect, Ui};

pub fn shared(ui: &mut Ui<bool>, left: Rect, right: Rect, checked: bool) {
    for (owner, area) in [(2090, left), (2095, right)] {
        let item = MenuItem::new(owner + 2, "Check", !checked).checked(checked);
        ui.context_menu(owner, area, [item]);
    }
}
```

Only the visible part of a region responds to a click. If two regions overlap, the menu includes both sets of commands in declaration order.

## Destructive actions

Use [`.destructive()`](/docs/api/lil-ui/MenuItem#method.destructive) to highlight an action that clears data. Selecting it runs the command immediately. Here **Clear count** sends zero and becomes unavailable until the count increases.

```rust
use lil_ui::{MenuItem, Rect, Ui};

pub fn count(ui: &mut Ui<u32>, area: Rect, n: u32) {
    let add = MenuItem::new(2122, "Add one", n.saturating_add(1));
    let clear = MenuItem::new(2123, "Clear count", 0)
        .symbol("trash")
        .destructive()
        .enabled(n > 0);
    ui.context_menu(2120, area, [add, MenuItem::separator(), clear]);
}
```

## Long menus

Pass an iterator to build the menu from data. This example gives each number a stable ID and marks the current value. For a list that can change order, derive each ID from the item itself.

```rust
use lil_ui::{MenuItem, Rect, Ui};

pub fn numbers(ui: &mut Ui<u32>, area: Rect, selected: u32) {
    let items = (1..=100).map(|n| {
        let item = MenuItem::new(2150 + n, n.to_string(), n);
        item.radio(n == selected)
    });
    ui.context_menu(2140, area, items);
}
```

## Reuse a button

In a [system-styled window](/docs/guides/macos), [`Ui::context_item_for`](/docs/api/lil-ui/Ui#method.context_item_for) can reuse a visible [button](/docs/components/button). The entry follows its label, enabled state and action. If the button is missing or fully clipped, the entry disappears.

```rust
use lil_ui::{ButtonFace, Control, Rect, Ui};

#[derive(Clone, Copy)]
pub struct Pin(pub u32);

pub fn pin_note(ui: &mut Ui<Pin>, slot: Rect, row: Rect, note_id: u32) {
    const PIN: u32 = 2;
    ui.system_button(
        PIN,
        slot,
        Control::button("Pin note", Pin(note_id)),
        ButtonFace::Symbol("pin"),
    );
    ui.context_item_for(note_id, row, PIN, Some("pin"));
}
```

Call this once for the selected note. If the selection changes while the menu is open, the old entry cannot pin the new selection. For a window command, [`Ui::context_item`](/docs/api/lil-ui/Ui#method.context_item) uses owner zero. [Notes](https://github.com/851-labs/lil.tech/blob/main/Rust/apps/lil-notes/src/view/macos.rs) offers **New note** across the entire list this way.

## Focus and headless testing

Commands created with `context_menu` stay out of the view’s Tab order. Choosing one leaves keyboard focus in the view. These commands also work [headlessly](/docs/guides/headless) without a system style.

Inspect the rows with [`menu_entries`](/docs/api/lil-ui/SystemControls#method.menu_entries). For the palette above, pass the owner and command ID to [`activate_menu`](/docs/api/lil-ui/Runtime#method.activate_menu). The runtime ignores a missing or disabled command, or one that now belongs to another owner.

```rust
use lil_ui::{App, Runtime};
use std::time::Duration;

pub fn choose_green<A: App>(rt: &mut Runtime<A>) {
    let rows = rt.system_controls().menu_entries();
    assert!(rows.iter().any(|row| row.owner == 163 && row.id == 161));
    assert!(!rt.activate_menu(Duration::ZERO, 999, 161).handled);
    assert!(rt.activate_menu(Duration::ZERO, 163, 161).handled);
}
```
