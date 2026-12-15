//! Keep OS-specific objects and command dispatch out of the portable scene.

use crate::{App, ButtonFace, Decoration, Role, Runtime, Tint, Widget};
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
    for entry in controls.menu() {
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
    views
}
