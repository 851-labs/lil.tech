//! Keep OS-specific objects and command dispatch out of the portable scene.

use crate::{App, ButtonFace, Decoration, MenuEntry, MenuRole, Role, Runtime, Tint, Widget};
use lil_macos::controls::{self, Control, Kind};

pub(super) fn sync<A: App>(rt: &Runtime<A>) {
    controls::update(&views(rt), rt.focused());
}

pub(super) fn views<A: App>(rt: &Runtime<A>) -> Vec<Control<'_>> {
    let controls = rt.system_controls();
    let mut views = Vec::new();
    for &(id, bounds, decoration) in controls.decorations() {
        let (kind, selected) = match decoration {
            Decoration::Glass => (Kind::Glass, false),
            Decoration::Symbol(symbol, accent) => (Kind::Image(symbol), accent),
        };
        views.push(Control {
            id,
            bounds,
            label: "",
            kind,
            selected,
            enabled: false,
        });
    }
    for el in rt.elements() {
        let Some(widget) = controls.widget(el.id) else {
            continue;
        };
        let kind = match widget {
            Widget::Button(ButtonFace::Push) => Kind::Button,
            Widget::Button(ButtonFace::Prominent) => Kind::Prominent,
            Widget::Button(ButtonFace::Symbol(name)) => Kind::Symbol(name),
            Widget::Button(ButtonFace::Flexible(size, tint)) => Kind::Flexible {
                size,
                tint: match tint {
                    Tint::Standard => controls::Tint::Standard,
                    Tint::Gray => controls::Tint::Gray,
                    Tint::Orange => controls::Tint::Orange,
                    Tint::Accent => controls::Tint::Accent,
                },
            },
            Widget::Switch => Kind::Switch,
            Widget::Segment(group) => Kind::Segment(group),
            Widget::Search => Kind::Search(rt.field_value(el.id).unwrap_or_default()),
        };
        views.push(Control {
            id: el.id,
            bounds: el.bounds,
            label: &el.label,
            kind,
            selected: matches!(
                el.role,
                Role::Toggle { checked: true } | Role::Choice { selected: true }
            ),
            enabled: el.enabled,
        });
    }
    // A context_item may reference a button declared later in the view.
    // Resolve it now without moving it ahead of earlier context_menu rows.
    let mut start = 0;
    let rows = controls.menu_entries();
    for (entry, &end) in controls.menu().iter().zip(&controls.menu_offsets) {
        views.extend(rows[start..end].iter().map(menu_row));
        start = end;
        if let Some(el) = rt
            .elements()
            .iter()
            .find(|e| e.id == entry.target && e.role == Role::Button)
        {
            views.push(Control {
                id: el.id,
                bounds: entry.bounds,
                label: &el.label,
                kind: Kind::ContextItem {
                    owner: entry.owner,
                    symbol: entry.symbol,
                },
                selected: false,
                enabled: el.enabled,
            });
        }
    }
    views.extend(rows[start..].iter().map(menu_row));
    views
}

fn menu_row(entry: &MenuEntry) -> Control<'_> {
    let role = match entry.role {
        MenuRole::Action => controls::MenuRole::Action,
        MenuRole::Check => controls::MenuRole::Check,
        MenuRole::Mixed => controls::MenuRole::Mixed,
        MenuRole::Radio => controls::MenuRole::Radio,
        MenuRole::Separator => controls::MenuRole::Separator,
        MenuRole::Header => controls::MenuRole::Header,
        MenuRole::Submenu => controls::MenuRole::Submenu,
    };
    Control {
        id: entry.id,
        bounds: entry.bounds,
        label: &entry.label,
        kind: Kind::MenuItem {
            owner: entry.owner,
            depth: entry.depth,
            role,
            symbol: entry.symbol,
            destructive: entry.destructive,
        },
        selected: entry.selected,
        enabled: entry.enabled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ButtonStyle, MenuItem, SystemStyle, Ui};

    #[test]
    fn native_menus_keep_button_references_and_independent_commands() {
        struct Menu;
        impl App for Menu {
            type Action = ();
            fn view(&self, ui: &mut Ui<()>) {
                ui.context_item(ui.bounds(), 99, None);
                ui.context_menu(42, ui.bounds(), [MenuItem::header("Document")]);
                ui.context_item_for(42, ui.bounds(), 1, None);
                ui.button(1, ui.bounds(), "Open", (), ButtonStyle::default());
                ui.context_menu(
                    42,
                    ui.bounds(),
                    [MenuItem::submenu(
                        "Options",
                        [MenuItem::new(2, "Pin", ()).symbol("pin").checked(true)],
                    )
                    .enabled(false)],
                );
            }
            fn update(&mut self, _: ()) -> Result<(), String> {
                Ok(())
            }
        }
        let mut rt = Runtime::new(Menu, 100., 40.);
        rt.set_system_style(Some(SystemStyle::default()));
        let items = views(&rt);
        assert_eq!(items.len(), 4);
        assert_eq!((items[0].id, items[0].label), (0, "Document"));
        assert_eq!((items[1].id, items[1].label), (1, "Open"));
        assert!(matches!(items[1].kind, Kind::ContextItem { owner: 42, .. }));
        assert_eq!((items[2].id, items[2].label), (0, "Options"));
        assert_eq!((items[3].id, items[3].label), (2, "Pin"));
        assert_eq!(
            items[3].kind,
            Kind::MenuItem {
                owner: 42,
                depth: 1,
                role: controls::MenuRole::Check,
                symbol: Some("pin"),
                destructive: false,
            }
        );
        assert!(items[3].selected && !items[3].enabled);
    }
}
