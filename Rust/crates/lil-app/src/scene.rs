//! Draw and hit-test the same workspace frame, in window points.

use lil_layout::{
    ContentFrame, DividerFrame, DividerId, Frame, PaneFrame, PaneId, TabFrame, TabId,
};
use lil_scene::{Align, Color, Rect, Scene};

use crate::theme;

const TITLE_BAR: f32 = 44.0;
const TABS_LEFT: f32 = 84.0; // Leave room for the window buttons.
const TABS_RIGHT: f32 = 150.0; // Leave room for the slow motion badge.
const MARGIN: f32 = 6.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Hit {
    #[default]
    None,
    TitleBar,
    Tab(TabId),
    Pane(PaneId),
    Divider(DividerFrame),
}

#[derive(Default)]
pub struct Overlay {
    pub hover: Hit,
    pub dragged_divider: Option<DividerId>,
    pub slowness: f32,
    /// Replays can show a keyboard shortcut and a pointer with its button down or up.
    pub caption: Option<String>,
    pub pointer: Option<(f32, f32, bool)>,
}

/// The tab strip and pane area passed to the session.
pub fn bounds(width: f32, height: f32) -> (Rect, Rect) {
    let top = TITLE_BAR - 2.0;
    (
        Rect::new(
            TABS_LEFT,
            8.0,
            (width - TABS_LEFT - TABS_RIGHT).max(0.0),
            TITLE_BAR - 16.0,
        ),
        Rect::new(
            MARGIN,
            top,
            (width - 2.0 * MARGIN).max(0.0),
            (height - top - MARGIN).max(0.0),
        ),
    )
}

fn visible(rect: Rect) -> bool {
    rect.w >= 1.0 && rect.h >= 1.0
}

/// Back to front. A dragged pill covers the others even as they change places.
fn pills(frame: &Frame) -> impl DoubleEndedIterator<Item = &TabFrame> {
    let mut tabs: Vec<_> = frame
        .tabs
        .iter()
        .filter(|tab| tab.presence > 0.0 && visible(tab.pill))
        .collect();
    tabs.sort_by(|a, b| a.lift.total_cmp(&b.lift));
    tabs.into_iter()
}

/// The active page covers a departing one, including its focus ring.
fn pages(frame: &Frame) -> Vec<(&TabFrame, &ContentFrame)> {
    let mut pages: Vec<_> = frame
        .tabs
        .iter()
        .filter(|tab| tab.presence > 0.0)
        .filter_map(|tab| Some((tab, tab.content.as_ref()?)))
        .collect();
    pages.sort_by(|(a, _), (b, _)| {
        a.active
            .cmp(&b.active)
            .then(a.presence.total_cmp(&b.presence))
    });
    pages
}

fn panes(page: &ContentFrame) -> impl DoubleEndedIterator<Item = &PaneFrame> {
    page.panes
        .iter()
        .filter(|pane| pane.opacity > 0.0 && visible(pane.rect))
}

/// Walk the drawing order backwards. The indicator, rings and replay annotations
/// don't intercept a press on the controls beneath them.
pub fn hit_test(frame: &Frame, width: f32, height: f32, x: f32, y: f32) -> Hit {
    if !Rect::new(0.0, 0.0, width, height).contains(x, y) {
        return Hit::None;
    }
    let pages = pages(frame);
    for (_, page) in pages.iter().rev() {
        if let Some(divider) = page.dividers.iter().rev().find(|d| d.rect.contains(x, y)) {
            return Hit::Divider(*divider);
        }
    }
    for (_, page) in pages.iter().rev() {
        if let Some(pane) = panes(page).rev().find(|p| p.rect.contains(x, y)) {
            return Hit::Pane(pane.id);
        }
    }
    if let Some(tab) = pills(frame).rev().find(|tab| tab.pill.contains(x, y)) {
        Hit::Tab(tab.id)
    } else if y < TITLE_BAR {
        Hit::TitleBar
    } else {
        Hit::None
    }
}

/// Content is clipped inside its pane and below the focus ring. The painter
/// receives the same bounds and opacity as the pane's background.
pub fn draw_with(
    frame: &Frame,
    width: f32,
    height: f32,
    overlay: &Overlay,
    mut paint: impl FnMut(&mut Scene, &PaneFrame, f32),
) -> Scene {
    let viewport = Rect::new(0.0, 0.0, width, height);
    let mut scene = Scene::new(viewport);
    scene.rect(viewport, theme::WINDOW);
    scene.quad(
        frame.indicator,
        theme::TAB_ACTIVE,
        8.0,
        0.0,
        Color::TRANSPARENT,
    );
    for tab in pills(frame) {
        draw_tab(&mut scene, tab, overlay.hover == Hit::Tab(tab.id));
    }
    scene.text(
        Rect::new(width - TABS_RIGHT, 13.0, TABS_RIGHT - 14.0, 18.0),
        "slow motion ¼×",
        12.0,
        theme::ACCENT.opacity(overlay.slowness),
        false,
        Align::Right,
    );

    let pages = pages(frame);
    for (tab, page) in &pages {
        for pane in panes(page) {
            let opacity = pane.opacity * tab.presence;
            let fill = theme::PANE
                .mix(theme::PANE_FOCUSED, pane.focus)
                .opacity(opacity);
            scene.quad(pane.rect, fill, 10.0, 1.0, theme::BORDER.opacity(opacity));
            scene.with_clip(pane.rect.inset(1.), |scene| paint(scene, pane, opacity));
        }
        if visible(page.ring) {
            scene.quad(
                page.ring,
                Color::TRANSPARENT,
                10.0,
                2.0,
                theme::ACCENT.opacity(tab.presence),
            );
        }
    }
    for (_, page) in pages {
        for divider in &page.dividers {
            let hovered = matches!(overlay.hover, Hit::Divider(d) if d.id == divider.id);
            if hovered || overlay.dragged_divider == Some(divider.id) {
                scene.quad(
                    divider.rect,
                    theme::ACCENT.opacity(0.45),
                    4.0,
                    0.0,
                    Color::TRANSPARENT,
                );
            }
        }
    }
    if let Some((x, y, pressed)) = overlay.pointer {
        let size = if pressed { 12.0 } else { 15.0 };
        let radius = size / 2.0;
        scene.quad(
            Rect::new(x - radius, y - radius, size, size),
            theme::TEXT.opacity(if pressed { 0.9 } else { 0.25 }),
            radius,
            2.0,
            theme::TEXT,
        );
    }
    if let Some(caption) = &overlay.caption {
        // Allow extra space for modifier key symbols in the replay caption.
        let text_width: f32 = caption
            .chars()
            .map(|c| if c.is_ascii() { 7.0 } else { 13.0 })
            .sum();
        let w = (text_width + 26.0).min(width);
        let plate = Rect::new((width - w) / 2.0, height - 49.0, w, 33.0);
        scene.quad(plate, theme::TAB_ACTIVE, 9.0, 1.0, theme::BORDER);
        scene.text(plate, caption, 14.0, theme::TEXT, false, Align::Center);
    }
    scene
}

fn draw_tab(scene: &mut Scene, tab: &TabFrame, hovered: bool) {
    let lift = tab.lift * tab.presence;
    let fill = if hovered && !tab.active && tab.lift == 0.0 {
        theme::TAB_HOVER.opacity(tab.presence)
    } else {
        theme::TAB_HOVER
            .mix(theme::TAB_ACTIVE, tab.selected)
            .opacity(lift)
    };
    scene.quad(tab.pill, fill, 8.0, 1.0, theme::BORDER.opacity(lift));
    scene.text(
        tab.pill.inset(1.0),
        format!("tab {}", tab.id.0),
        13.0,
        theme::MUTED
            .mix(theme::TEXT, tab.selected)
            .opacity(tab.presence),
        false,
        Align::Center,
    );
}

#[cfg(test)]
fn draw(frame: &Frame, width: f32, height: f32, overlay: &Overlay) -> Scene {
    draw_with(frame, width, height, overlay, placeholder)
}

pub fn placeholder(scene: &mut Scene, pane: &PaneFrame, opacity: f32) {
    let rect = pane.rect;
    let id = pane.id.0;
    let color = theme::pane_color(id).opacity(opacity);
    let border = theme::BORDER.opacity(opacity);

    // The title and lines stay put while an opening pane uncovers them.
    let inside = rect.inset(1.0);
    let x = inside.x + 14.0;
    let y = inside.y + 12.0;
    let title_height = 19.5;
    scene.quad(
        Rect::new(x, y + (title_height - 8.0) * 0.5, 8.0, 8.0),
        color,
        4.0,
        0.0,
        Color::TRANSPARENT,
    );
    scene.text(
        Rect::new(x + 16.0, y, inside.w - 30.0, title_height),
        format!("pane {id}"),
        12.0,
        theme::MUTED.mix(theme::TEXT, pane.focus).opacity(opacity),
        false,
        Align::Left,
    );
    for line in 0..3 {
        let w = 44.0 + ((id % 70 * 37 + line * 53) % 70) as f32;
        scene.quad(
            Rect::new(x, y + title_height + 13.0 + line as f32 * 15.0, w, 6.0),
            border,
            3.0,
            0.0,
            Color::TRANSPARENT,
        );
    }
    let size = (rect.w.min(rect.h) * 0.4).clamp(18.0, 84.0).round();
    scene.text(
        rect,
        id.to_string(),
        size,
        color.opacity(0.22 + 0.4 * pane.focus),
        true,
        Align::Center,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use lil_layout::{Direction, Workspace};
    use lil_scene::Command;

    const W: f32 = 1000.0;
    const H: f32 = 700.0;

    fn workspace() -> Workspace {
        let (bar, content) = bounds(W, H);
        let mut workspace = Workspace::default();
        workspace.set_bounds(bar, content);
        workspace
    }

    fn hit(frame: &Frame, x: f32, y: f32) -> Hit {
        hit_test(frame, W, H, x, y)
    }

    #[test]
    fn custom_pane_content_is_clipped_and_stops_accepting_input_on_close() {
        let mut w = workspace();
        let first = w.focused_pane();
        let second = w.split(lil_layout::Direction::Right);
        w.finish_animations();
        let frame = w.frame();
        let mut expected = Vec::new();
        let ink = Color::rgb(0x773355);
        let scene = draw_with(&frame, W, H, &Overlay::default(), |scene, pane, _| {
            expected.push(pane.rect.inset(1.));
            scene.rect(scene.viewport(), ink);
        });
        let clips: Vec<_> = scene
            .commands()
            .iter()
            .filter_map(|command| match command {
                lil_scene::Command::Quad(q) if q.fill == ink => Some(q.clip),
                _ => None,
            })
            .collect();
        assert_eq!(clips, expected);
        assert_eq!(clips.len(), 2);
        w.close_pane();
        assert!(!w.contains_pane(second));
        w.new_tab();
        assert!(w.contains_pane(first));
        w.activate_tab(TabId(1));
        w.close_tab();
        assert!(!w.contains_pane(first));
    }

    #[test]
    fn title_bar_and_panes_only_take_presses_inside_the_window() {
        let frame = workspace().frame();
        let pill = frame.tabs[0].pill;
        assert_eq!(hit(&frame, pill.x, pill.y), Hit::Tab(TabId(1)));
        assert_eq!(hit(&frame, pill.right(), pill.y), Hit::TitleBar);
        assert_eq!(hit(&frame, W, pill.y), Hit::None);
        assert_eq!(hit(&frame, 0.0, TITLE_BAR), Hit::None);
        assert_eq!(hit(&frame, 10.0, 46.0), Hit::Pane(PaneId(1)));
        assert_eq!(hit_test(&frame, 200.0, H, 220.0, 80.0), Hit::None);
        assert_eq!(hit_test(&frame, W, 60.0, 120.0, 60.0), Hit::None);
        let (bar, content) = bounds(0.0, 0.0);
        assert_eq!((bar.w, content.w, content.h), (0.0, 0.0, 0.0));
        assert!(
            draw(&frame, 0.0, 0.0, &Overlay::default())
                .commands()
                .is_empty()
        );
    }

    #[test]
    fn a_lifted_tab_covers_the_other_label_and_takes_the_press() {
        let mut workspace = workspace();
        workspace.new_tab();
        workspace.finish_animations();
        let mut frame = workspace.frame();
        let pill = frame.tabs[0].pill;
        frame.tabs[1].pill = pill;
        assert_eq!(hit(&frame, pill.x, pill.y), Hit::Tab(TabId(2)));
        frame.tabs[0].lift = 1.0;
        assert_eq!(hit(&frame, pill.x, pill.y), Hit::Tab(TabId(1)));
        let scene = draw(&frame, W, H, &Overlay::default());
        let labels: Vec<_> = scene
            .commands()
            .iter()
            .filter_map(|cmd| match cmd {
                Command::Text(t) if t.text.starts_with("tab ") => Some(t.text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(labels, ["tab 2", "tab 1"]);
        frame.tabs[0].presence = 0.0;
        assert_eq!(hit(&frame, pill.x, pill.y), Hit::Tab(TabId(2)));
    }

    #[test]
    fn dividers_win_even_while_panes_overlap() {
        let mut workspace = workspace();
        let second = workspace.split(Direction::Right);
        workspace.finish_animations();
        let mut frame = workspace.frame();
        let page = frame.tabs[0].content.as_mut().unwrap();
        let divider = page.dividers[0];
        page.panes[1].rect = Rect::new(0.0, 50.0, W, H - 50.0);
        assert_eq!(hit(&frame, 100.0, 100.0), Hit::Pane(second));
        assert_eq!(hit(&frame, divider.rect.x, 100.0), Hit::Divider(divider));
        assert_eq!(hit(&frame, divider.rect.right(), 100.0), Hit::Pane(second));
        let hovered = Overlay {
            hover: Hit::Divider(divider),
            ..Overlay::default()
        };
        let dragged = Overlay {
            dragged_divider: Some(divider.id),
            ..Overlay::default()
        };
        let scene = draw(&frame, W, H, &dragged);
        assert_eq!(scene, draw(&frame, W, H, &hovered));
        assert!(
            matches!(scene.commands().last(), Some(Command::Quad(q)) if q.bounds == divider.rect)
        );
        frame.tabs[0].content.as_mut().unwrap().panes[1].opacity = 0.0;
        assert_eq!(hit(&frame, 100.0, 100.0), Hit::Pane(PaneId(1)));
    }

    #[test]
    fn a_departing_focus_ring_stays_behind_the_active_pane() {
        let mut frame = workspace().frame();
        let mut departing = frame.tabs[0].clone();
        departing.active = false;
        departing.id = TabId(2);
        let page = departing.content.as_mut().unwrap();
        page.panes[0].id = PaneId(2);
        page.ring = page.ring.translated(8.0, 0.0);
        let ring = page.ring;
        frame.tabs.push(departing);
        frame.tabs[0].presence = 0.5;
        assert_eq!(hit(&frame, 100.0, 100.0), Hit::Pane(PaneId(1)));
        let scene = draw(&frame, W, H, &Overlay::default());
        assert!(scene.commands().windows(2).any(|pair| matches!(
            pair,
            [Command::Quad(a), Command::Quad(b)]
                if a.bounds == ring && b.fill == theme::PANE_FOCUSED.opacity(0.5)
        )));
    }

    #[test]
    fn a_partial_pane_clips_lines_and_keeps_the_numeral_centred_in_the_full_pane() {
        let mut frame = workspace().frame();
        let rect = Rect::new(-10.0, 50.0, 50.0, 80.0);
        frame.tabs[0].content.as_mut().unwrap().panes[0].rect = rect;
        let scene = draw(&frame, W, H, &Overlay::default());
        assert!(scene.commands().iter().any(|cmd| matches!(cmd,
            Command::Text(t) if t.bold && t.bounds == rect && t.clip == Rect::new(0.0, 51.0, 39.0, 78.0)
        )));
        assert!(scene.commands().iter().any(|cmd| matches!(cmd,
            Command::Quad(q) if q.bounds.h == 6.0 && q.bounds.right() > rect.right() && q.clip.right() == 39.0
        )));
        assert_eq!(hit(&frame, -1.0, 80.0), Hit::None);
        assert_eq!(hit(&frame, 0.0, 80.0), Hit::Pane(PaneId(1)));
    }
}
