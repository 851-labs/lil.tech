//! Tabs, each with a split tree of panes, and everything about how they move.
//!
//! A [`Workspace`] is driven in three ways:
//!
//! - operations (`split`, `close_pane`, `new_tab`, …) change what the layout should be;
//! - [`Workspace::tick`] advances time, or [`Workspace::finish_animations`] skips motion;
//! - [`Workspace::frame`] says where everything is right now, for drawing.
//!
//! No operation moves anything on screen. Each one only changes where springs are heading, so
//! it's the next ticks that move things, starting from wherever they are and at whatever speed
//! they have. Operations that have to rearrange the layout at once (swapping panes, switching
//! the active tab, reordering tabs) measure what's on screen before and after, and put the
//! difference into offset springs that then run down to zero. That's for what's on screen:
//! a tab's panes that are out of view before and after just are where they belong.
//!
//! Two things are moved by hand, and so do move at once: a divider that's dragged, and a tab
//! that's dragged along the tab bar. Both stay under the pointer. Everything around them still
//! moves on springs.

use lil_motion::{Spring, SpringParams};

use crate::Step;
use crate::tree::{
    DividerId, Ids, Mode, Node, POINT_PRECISION, Pane, PaneId, Tile, UNIT_PRECISION,
};
use crate::{Axis, Direction, Rect};

/// Identifies one tab within a workspace, even when the tab changes position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TabId(pub u32);

/// Sizes and the feel of the motion.
#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// The room between two panes.
    pub gap: f32,
    /// The least a resize leaves of a pane.
    pub min_pane: f32,
    /// A tab's width in the tab bar, when there's room.
    pub tab_width: f32,
    /// The room between two tabs in the tab bar.
    pub tab_gap: f32,
    /// The room between two tabs' panes while one slides in after the other.
    pub page_gap: f32,
    /// The spring for panes: splits, sizes, focus and zoom.
    pub panes: SpringParams,
    /// The spring for tabs: the tab bar and the slide between tabs.
    pub tabs: SpringParams,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            gap: 8.0,
            min_pane: 48.0,
            tab_width: 168.0,
            tab_gap: 6.0,
            page_gap: 24.0,
            panes: SpringParams::new(0.42, 0.12),
            tabs: SpringParams::new(0.45, 0.1),
        }
    }
}

#[derive(Clone, Debug)]
struct Tab {
    id: TabId,
    root: Node,
    /// The panes that are staying, least recently focused first. The last one has focus.
    focus_order: Vec<PaneId>,
    zoomed: Option<PaneId>,
    presence: Spring,
    exiting: bool,
    /// How far the tab's pill is from its home, in points. Its home is its place in the tab bar,
    /// or under the pointer while it's dragged.
    bar_shift: Spring,
    /// 1 while it's the active tab.
    selected: Spring,
    /// 1 while it's dragged: it's drawn over the other tabs.
    lift: Spring,
    /// How far the tab's panes are from their place in the row of tabs, in pages.
    page_shift: Spring,
    /// How far the focus ring is from the focused pane: x, y, width, height.
    ring: [Spring; 4],
}

/// A tab that's being dragged along the tab bar.
#[derive(Clone, Copy, Debug)]
struct TabDrag {
    tab: TabId,
    /// From the pill's left edge to the pointer.
    grab: f32,
    /// Where the pointer is, along the tab bar.
    pointer: f32,
}

/// Tabs of panes in splits, with their motion.
#[derive(Debug)]
pub struct Workspace {
    config: Config,
    tabs: Vec<Tab>,
    active: TabId,
    /// How far the row of tabs' panes is from showing the active tab, in pages.
    camera: Spring,
    /// How far the tab bar's highlight is from the active tab's pill: x and width.
    indicator: [Spring; 2],
    tab_drag: Option<TabDrag>,
    bar: Rect,
    content: Rect,
    ids: Ids,
    last_pane: u32,
    last_tab: u32,
}

/// Where everything is at one moment, in window points.
#[derive(Clone, Debug)]
pub struct Frame {
    /// In tab bar order.
    pub tabs: Vec<TabFrame>,
    /// The tab bar's highlight, which follows the active tab.
    pub indicator: Rect,
}

#[derive(Clone, Debug)]
pub struct TabFrame {
    pub id: TabId,
    pub active: bool,
    /// Its place in the tab bar.
    pub pill: Rect,
    /// 0 when it isn't there, 1 when it is.
    pub presence: f32,
    /// 1 when it's the active tab. It follows `active` on a spring.
    pub selected: f32,
    /// 1 while it's dragged, and on its way back to 0 while it settles after. A tab with more
    /// lift is drawn over one with less.
    pub lift: f32,
    /// Its panes, while any of them are in view.
    pub content: Option<ContentFrame>,
}

#[derive(Clone, Debug)]
pub struct ContentFrame {
    /// In drawing order: the last one is on top.
    pub panes: Vec<PaneFrame>,
    /// What can be dragged to resize. Only the active tab has any.
    pub dividers: Vec<DividerFrame>,
    /// The focus ring, which follows the focused pane.
    pub ring: Rect,
}

#[derive(Clone, Copy, Debug)]
pub struct PaneFrame {
    pub id: PaneId,
    pub rect: Rect,
    pub opacity: f32,
    /// 1 when it has focus.
    pub focus: f32,
    /// 1 when it's zoomed to fill the tab.
    pub zoom: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DividerFrame {
    pub id: DividerId,
    /// The axis of the split it's in: a horizontal split's divider is dragged sideways.
    pub axis: Axis,
    pub rect: Rect,
}

/// Whether panes this many pages from the content area show in it at all.
fn in_view(page: f32) -> bool {
    page.abs() < 1.0
}

/// A rectangle with no negative size. Offsets are added to sizes unclamped, so that making up
/// for a jump is exact, and only what's drawn is clamped.
fn positive(rect: Rect) -> Rect {
    Rect::new(rect.x, rect.y, rect.w.max(0.0), rect.h.max(0.0))
}

impl Tab {
    fn new(id: TabId, pane: PaneId, presence: Spring) -> Self {
        let mut tab = Self {
            id,
            root: Node::Leaf(Pane::new(pane)),
            focus_order: vec![pane],
            zoomed: None,
            presence,
            exiting: false,
            bar_shift: Spring::at(0.0),
            selected: Spring::at(0.0),
            lift: Spring::at(0.0),
            page_shift: Spring::at(0.0),
            ring: [Spring::at(0.0); 4],
        };
        // The first pane has focus from the start: its focus doesn't animate in.
        if let Some(pane) = tab.root.pane_mut(pane) {
            pane.focus.jump(1.0);
        }
        tab
    }

    fn focused(&self) -> PaneId {
        *self.focus_order.last().expect("a tab has a focused pane")
    }

    fn focus(&mut self, id: PaneId) {
        self.focus_order.retain(|other| *other != id);
        self.focus_order.push(id);
    }

    /// Points every pane's focus and zoom springs at what the tab's state says.
    fn sync(&mut self) {
        let (focused, zoomed) = (self.focused(), self.zoomed);
        self.root.each_pane_mut(&mut |pane| {
            pane.focus
                .set_target(if pane.id == focused { 1.0 } else { 0.0 });
            pane.zoom
                .set_target(if Some(pane.id) == zoomed { 1.0 } else { 0.0 });
        });
    }

    /// Where a pane is drawn, before the gap around it is taken off.
    fn shown(&self, tiles: &[Tile], id: PaneId, area: Rect) -> Rect {
        tiles
            .iter()
            .find(|tile| tile.pane.id == id)
            .map(|tile| tile.pane.shown(tile.rect, area))
            .unwrap_or_default()
    }

    /// Where the focus ring is drawn, before the gap is taken off. On its way to a pane that's
    /// smaller than the ring's overshoot, its size can be below zero: see [`positive`].
    fn ring_rect(&self, tiles: &[Tile], area: Rect) -> Rect {
        let pane = self.shown(tiles, self.focused(), area);
        let [x, y, w, h] = self.ring.map(|spring| spring.value());
        Rect::new(pane.x + x, pane.y + y, pane.w + w, pane.h + h)
    }

    /// The pane to go to from the focused one, by where panes will be once they've settled.
    /// Among the panes that share that edge, it's the one focused most recently.
    fn neighbor(&self, direction: Direction, area: Rect) -> Option<PaneId> {
        const SLACK: f32 = 0.5;
        let tiles: Vec<Tile> = self
            .root
            .tiles(area, Mode::Settled)
            .into_iter()
            .filter(|tile| !tile.exiting)
            .collect();
        let from = tiles
            .iter()
            .find(|tile| tile.pane.id == self.focused())?
            .rect;
        let axis = direction.axis();
        let cross = match axis {
            Axis::Horizontal => Axis::Vertical,
            Axis::Vertical => Axis::Horizontal,
        };
        let (from_start, from_len) = from.span(axis);
        let (from_cross, from_cross_len) = from.span(cross);
        tiles
            .iter()
            .filter(|tile| tile.pane.id != self.focused())
            .filter_map(|tile| {
                let (start, len) = tile.rect.span(axis);
                let distance = if direction.is_forward() {
                    start - (from_start + from_len)
                } else {
                    from_start - (start + len)
                };
                let (cross_start, cross_len) = tile.rect.span(cross);
                let overlap = (from_cross + from_cross_len).min(cross_start + cross_len)
                    - from_cross.max(cross_start);
                let recency = self.focus_order.iter().position(|id| *id == tile.pane.id);
                (distance > -SLACK && overlap > SLACK).then_some((
                    tile.pane.id,
                    distance.round() as i64,
                    recency,
                ))
            })
            .min_by_key(|(_, distance, recency)| (*distance, std::cmp::Reverse(*recency)))
            .map(|(id, ..)| id)
    }

    /// The panes that are staying, in layout order.
    fn staying(&self, area: Rect) -> Vec<PaneId> {
        self.root
            .tiles(area, Mode::Settled)
            .into_iter()
            .filter(|tile| !tile.exiting)
            .map(|tile| tile.pane.id)
            .collect()
    }

    fn step(&mut self, step: Step, config: &Config) -> bool {
        let mut moving = step.apply(&mut self.presence, config.tabs, UNIT_PRECISION);
        moving |= step.apply(&mut self.bar_shift, config.tabs, POINT_PRECISION);
        moving |= step.apply(&mut self.selected, config.tabs, UNIT_PRECISION * 10.0);
        moving |= step.apply(&mut self.lift, config.tabs, UNIT_PRECISION * 10.0);
        moving |= step.apply(&mut self.page_shift, config.tabs, UNIT_PRECISION);
        for spring in &mut self.ring {
            moving |= step.apply(spring, config.panes, POINT_PRECISION);
        }
        moving |= self.root.step(step, config.panes);
        self.root.normalize();
        moving
    }

    fn content_frame(&self, area: Rect, dx: f32, config: &Config, active: bool) -> ContentFrame {
        let inset = config.gap / 2.0;
        let tiles = self.root.tiles(area, Mode::Live);
        let zoom_of = |tile: &Tile| tile.pane.zoom.value().clamp(0.0, 1.0);
        let mut panes: Vec<PaneFrame> = tiles
            .iter()
            .map(|tile| {
                // A zoomed pane covers the others, so they fade out under it.
                let covered = tiles
                    .iter()
                    .filter(|other| other.pane.id != tile.pane.id)
                    .map(zoom_of)
                    .fold(0.0, f32::max);
                PaneFrame {
                    id: tile.pane.id,
                    rect: tile
                        .pane
                        .shown(tile.rect, area)
                        .inset(inset)
                        .translated(dx, 0.0),
                    opacity: tile.pane.opacity.value().clamp(0.0, 1.0) * (1.0 - covered),
                    focus: tile.pane.focus.value().clamp(0.0, 1.0),
                    zoom: zoom_of(tile),
                }
            })
            .collect();
        panes.sort_by(|a, b| a.zoom.total_cmp(&b.zoom));
        let zooming = panes.iter().any(|pane| pane.zoom > 0.0);
        let dividers = if active && !zooming {
            self.root
                .dividers(area)
                .into_iter()
                .map(|divider| {
                    // The divider is the gap between the two panes, as wide as the gap is.
                    let cross = match divider.axis {
                        Axis::Horizontal => Axis::Vertical,
                        Axis::Vertical => Axis::Horizontal,
                    };
                    let (start, len) = divider.rect.span(divider.axis);
                    let (cross_start, cross_len) = divider.rect.span(cross);
                    let rect = divider
                        .rect
                        .with_span(divider.axis, start - inset, len + 2.0 * inset)
                        .with_span(
                            cross,
                            cross_start + inset,
                            (cross_len - 2.0 * inset).max(0.0),
                        );
                    DividerFrame {
                        id: divider.id,
                        axis: divider.axis,
                        rect: rect.translated(dx, 0.0),
                    }
                })
                .collect()
        } else {
            Vec::new()
        };
        ContentFrame {
            panes,
            dividers,
            ring: positive(self.ring_rect(&tiles, area))
                .inset(inset)
                .translated(dx, 0.0),
        }
    }
}

impl Default for Workspace {
    fn default() -> Self {
        Self::new(Config::default())
    }
}

impl Workspace {
    /// A workspace with one tab holding one pane, at rest.
    pub fn new(config: Config) -> Self {
        let mut first = Tab::new(TabId(1), PaneId(1), Spring::at(1.0));
        first.selected.jump(1.0);
        Self {
            config,
            tabs: vec![first],
            active: TabId(1),
            camera: Spring::at(0.0),
            indicator: [Spring::at(0.0); 2],
            tab_drag: None,
            bar: Rect::default(),
            content: Rect::default(),
            ids: Ids::default(),
            last_pane: 1,
            last_tab: 1,
        }
    }

    /// Says where the tab bar's tabs go, and where a tab's panes go.
    pub fn set_bounds(&mut self, bar: Rect, content: Rect) {
        self.bar = bar;
        self.content = content;
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Where the tab bar's tabs go.
    pub fn bar(&self) -> Rect {
        self.bar
    }

    // Reading

    pub fn active_tab(&self) -> TabId {
        self.active
    }

    pub fn focused_pane(&self) -> PaneId {
        self.tabs[self.active_index()].focused()
    }

    pub fn is_zoomed(&self) -> bool {
        self.tabs[self.active_index()].zoomed.is_some()
    }

    /// The tabs that are staying, in tab bar order.
    pub fn tab_ids(&self) -> Vec<TabId> {
        self.tabs
            .iter()
            .filter(|tab| !tab.exiting)
            .map(|tab| tab.id)
            .collect()
    }

    /// Whether the active tab's panes are more than half way into view, with the tab bar's
    /// highlight as far onto its pill.
    ///
    /// It's for a key that's held down. The springs take about half a second to show a step to
    /// another tab, and a held key asks for 30 steps a second. Taking them all leaves the view
    /// showing the average of where it's been asked to go, which among tabs that wrap round is
    /// the middle one. So a key that repeats steps again only when this is true: the view then
    /// passes every tab in turn, as fast as it can show them, and stops on the one that's active
    /// when the key comes up. Separate presses aren't held back, however quick.
    pub fn shows_active_tab(&self) -> bool {
        self.pages()[self.active_index()].abs() < 0.5
    }

    /// Whether the focus ring is more than half way onto the focused pane. Like
    /// [`shows_active_tab`](Self::shows_active_tab), for a held key that steps from pane to pane.
    pub fn ring_is_on_focused_pane(&self) -> bool {
        let tab = &self.tabs[self.active_index()];
        let tiles = tab.root.tiles(self.content, Mode::Live);
        let pane = tab.shown(&tiles, tab.focused(), self.content);
        let [x, y, ..] = tab.ring.map(|spring| spring.value());
        x.abs() < pane.w / 2.0 && y.abs() < pane.h / 2.0
    }

    /// The tab that's being dragged.
    pub fn held_tab(&self) -> Option<TabId> {
        self.tab_drag.as_ref().map(|drag| drag.tab)
    }

    /// The active tab's panes that are staying, in layout order.
    pub fn pane_ids(&self) -> Vec<PaneId> {
        self.tabs[self.active_index()].staying(self.content)
    }

    /// An app stays alive on inactive tabs, but a closing pane stops receiving
    /// commands before it has finished fading away.
    pub fn contains_pane(&self, id: PaneId) -> bool {
        self.tabs
            .iter()
            .any(|tab| !tab.exiting && tab.focus_order.contains(&id))
    }

    /// Rectangles the active tab will show at rest, in window points.
    /// A script can check a split immediately without waiting for the springs.
    pub fn settled_panes(&self) -> Vec<(PaneId, Rect)> {
        let tab = &self.tabs[self.active_index()];
        let inset = self.config.gap / 2.;
        if let Some(id) = tab.zoomed {
            return vec![(id, self.content.inset(inset))];
        }
        tab.root
            .tiles(self.content, Mode::Settled)
            .into_iter()
            .filter(|tile| !tile.exiting)
            .map(|tile| (tile.pane.id, tile.rect.inset(inset)))
            .collect()
    }

    fn active_index(&self) -> usize {
        self.tabs
            .iter()
            .position(|tab| tab.id == self.active)
            .expect("the active tab exists")
    }

    /// Each tab's position in the row of tabs' panes, in pages. A tab that's entering or
    /// leaving takes part of a page.
    fn slots(&self) -> Vec<f32> {
        let mut at = 0.0;
        self.tabs
            .iter()
            .map(|tab| {
                let slot = at;
                at += tab.presence.value().clamp(0.0, 1.0);
                slot
            })
            .collect()
    }

    /// Where each tab's panes are drawn, in pages to the right of the content area.
    fn pages(&self) -> Vec<f32> {
        let slots = self.slots();
        let active = slots[self.active_index()];
        self.tabs
            .iter()
            .zip(&slots)
            .map(|(tab, slot)| slot - active + self.camera.value() + tab.page_shift.value())
            .collect()
    }

    /// Each tab's place in the tab bar. Tabs share the bar's width once they'd overflow it.
    fn pills(&self) -> Vec<Rect> {
        let Config {
            tab_width, tab_gap, ..
        } = self.config;
        let count: f32 = self
            .tabs
            .iter()
            .map(|tab| tab.presence.value().clamp(0.0, 1.0))
            .sum();
        let count = count.max(1.0);
        let width = ((self.bar.w - tab_gap * (count - 1.0)) / count).clamp(0.0, tab_width);
        let mut x = self.bar.x;
        self.tabs
            .iter()
            .map(|tab| {
                let presence = tab.presence.value().clamp(0.0, 1.0);
                let pill = Rect::new(x, self.bar.y, width * presence, self.bar.h);
                x += (width + tab_gap) * presence;
                pill
            })
            .collect()
    }

    /// Where a dragged tab's pill belongs: under the pointer, as far as the tab bar goes.
    fn held_x(&self, drag: &TabDrag, width: f32) -> f32 {
        let least = self.bar.x;
        let most = (self.bar.right() - width).max(least);
        (drag.pointer - drag.grab).clamp(least, most)
    }

    /// Where each tab's pill belongs: its place in the tab bar, unless it's being dragged.
    fn homes(&self) -> Vec<Rect> {
        let mut homes = self.pills();
        if let Some(drag) = &self.tab_drag
            && let Some(index) = self.tabs.iter().position(|tab| tab.id == drag.tab)
        {
            homes[index].x = self.held_x(drag, homes[index].w);
        }
        homes
    }

    /// Where each tab's pill is drawn: no further than the ends of the tab bar, however hard it
    /// was thrown.
    fn shown_pills(&self) -> Vec<Rect> {
        let least = self.bar.x;
        self.homes()
            .iter()
            .zip(&self.tabs)
            .map(|(pill, tab)| {
                let most = (self.bar.right() - pill.w).max(least);
                let x = (pill.x + tab.bar_shift.value()).clamp(least, most);
                Rect::new(x, pill.y, pill.w, pill.h)
            })
            .collect()
    }

    /// Where the tab bar's highlight is drawn. Like the focus ring's, its width can be below
    /// zero for a moment.
    fn indicator_rect(&self) -> Rect {
        let pill = self.shown_pills()[self.active_index()];
        let [x, w] = self.indicator.map(|spring| spring.value());
        Rect::new(pill.x + x, pill.y, pill.w + w, pill.h)
    }

    /// Where everything is now.
    pub fn frame(&self) -> Frame {
        let pills = self.shown_pills();
        let pages = self.pages();
        let page_width = self.content.w + self.config.page_gap;
        let tabs = self
            .tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| {
                let presence = tab.presence.value().clamp(0.0, 1.0);
                let active = tab.id == self.active;
                let in_view = in_view(pages[index]) && presence > 0.0;
                TabFrame {
                    id: tab.id,
                    active,
                    pill: pills[index],
                    presence,
                    selected: tab.selected.value().clamp(0.0, 1.0),
                    lift: tab.lift.value().clamp(0.0, 1.0),
                    content: in_view.then(|| {
                        tab.content_frame(
                            self.content,
                            pages[index] * page_width,
                            &self.config,
                            active,
                        )
                    }),
                }
            })
            .collect();
        Frame {
            tabs,
            indicator: positive(self.indicator_rect()),
        }
    }

    // Time

    /// Advances every spring by `dt` seconds. Returns whether anything is still moving: if not,
    /// nothing needs drawing again until the next operation.
    pub fn tick(&mut self, dt: f32) -> bool {
        // Other tabs can open or close under a stationary pointer.
        self.step_springs(Step::Advance(dt)) | self.reorder_around_held_tab()
    }

    /// Lands every spring on its target and removes closed tabs and panes. A drag stays held.
    pub fn finish_animations(&mut self) {
        if self.tab_drag.is_some() {
            // Final widths may put another tab under the pointer. Reorder first so the
            // resulting offsets land in this same frame.
            self.tabs.retain(|tab| !tab.exiting);
            for tab in &mut self.tabs {
                tab.presence.finish();
            }
            self.reorder_around_held_tab();
        }
        self.step_springs(Step::Finish);
    }

    fn step_springs(&mut self, step: Step) -> bool {
        let mut moving = step.apply(&mut self.camera, self.config.tabs, UNIT_PRECISION);
        for spring in &mut self.indicator {
            moving |= step.apply(spring, self.config.tabs, POINT_PRECISION);
        }
        for tab in &mut self.tabs {
            moving |= tab.step(step, &self.config);
        }
        // Tabs that have finished leaving take no room any more.
        self.tabs
            .retain(|tab| !(tab.exiting && tab.presence.is_settled()));
        moving
    }

    // Operations on the active tab's panes

    /// Runs an operation on the active tab, then makes up for whatever it moved at once.
    fn edit<R>(&mut self, operation: impl FnOnce(&mut Tab, &mut Ids, Rect, &Config) -> R) -> R {
        let area = self.content;
        let index = self.active_index();
        let tab = &mut self.tabs[index];
        let before = tab.root.tiles(area, Mode::Live);
        let ring_before = tab.ring_rect(&before, area);

        let result = operation(tab, &mut self.ids, area, &self.config);
        tab.root.normalize();
        tab.sync();

        // A pane whose place changed stays where it was on screen: the change goes into its
        // offset, which keeps its velocity and runs down to zero.
        for tile in tab.root.tiles(area, Mode::Live) {
            let Some(old) = before.iter().find(|old| old.pane.id == tile.pane.id) else {
                continue;
            };
            let (old, new) = (old.rect.components(), tile.rect.components());
            if old
                .iter()
                .zip(&new)
                .any(|(old, new)| (old - new).abs() > 1e-3)
                && let Some(pane) = tab.root.pane_mut(tile.pane.id)
            {
                for (spring, (old, new)) in pane.offset.iter_mut().zip(old.iter().zip(&new)) {
                    spring.shift(old - new);
                }
            }
        }
        // The same for the focus ring, which may have a new pane to go to.
        let after = tab.root.tiles(area, Mode::Live);
        let ring_now = tab.ring_rect(&after, area).components();
        for (spring, (old, new)) in tab
            .ring
            .iter_mut()
            .zip(ring_before.components().iter().zip(&ring_now))
        {
            spring.shift(old - new);
        }
        result
    }

    /// Moving, closing and resizing depend on which panes are siblings. When
    /// animation delays a merge, compute the intended sizes on a settled copy.
    /// The operation can run twice and must only edit its arguments.
    fn reshape<R>(&mut self, operation: impl Fn(&mut Tab, &mut Ids, Rect, &Config) -> R) -> R {
        self.edit(|tab, ids, area, config| {
            if !tab.root.has_temporary_group(None) {
                return operation(tab, ids, area, config);
            }
            let mut settled = tab.clone();
            settled.step(Step::Finish, config);
            operation(&mut settled, &mut ids.clone(), area, config);
            let result = operation(tab, ids, area, config);
            // Use fractions even when the window is minimized to zero points.
            let tiles = settled.root.tiles(Rect::new(0., 0., 1., 1.), Mode::Settled);
            let mut staying = tiles.into_iter().filter(|tile| !tile.exiting);
            tab.root.retarget(&mut staying);
            debug_assert!(staying.next().is_none());
            result
        })
    }

    /// Divides the focused pane's place with a new pane on the `direction` side, and focuses it.
    pub fn split(&mut self, direction: Direction) -> PaneId {
        self.last_pane += 1;
        let id = PaneId(self.last_pane);
        self.edit(|tab, ids, _, _| {
            tab.zoomed = None;
            tab.root
                .split(tab.focused(), direction, Pane::entering(id), ids);
            tab.focus(id);
        });
        id
    }

    /// Closes the focused pane, and its tab with it if it's the last one.
    pub fn close_pane(&mut self) {
        let last = self.reshape(|tab, _, _, _| {
            let id = tab.focused();
            if !tab.root.close(id) {
                return true;
            }
            tab.zoomed = None;
            tab.focus_order.retain(|other| *other != id);
            false
        });
        if last {
            self.close_tab();
        }
    }

    /// Focuses the pane on the `direction` side of the focused one.
    pub fn focus(&mut self, direction: Direction) {
        self.edit(|tab, _, area, _| {
            if let Some(neighbor) = tab.neighbor(direction, area) {
                tab.zoomed = None;
                tab.focus(neighbor);
            }
        });
    }

    /// Focuses the next pane in layout order (or the previous one), wrapping round.
    pub fn focus_next(&mut self, forward: bool) {
        self.edit(|tab, _, area, _| {
            let panes = tab.staying(area);
            let Some(at) = panes.iter().position(|id| *id == tab.focused()) else {
                return;
            };
            let next = if forward {
                (at + 1) % panes.len()
            } else {
                (at + panes.len() - 1) % panes.len()
            };
            if next != at {
                tab.zoomed = None;
                tab.focus(panes[next]);
            }
        });
    }

    /// Focuses a pane of the active tab, as a click does.
    pub fn focus_pane(&mut self, id: PaneId) {
        self.edit(|tab, _, area, _| {
            if id != tab.focused() && tab.staying(area).contains(&id) {
                tab.zoomed = None;
                tab.focus(id);
            }
        });
    }

    /// Exchanges the focused pane with the one on its `direction` side. Focus stays with it.
    pub fn swap(&mut self, direction: Direction) {
        self.edit(|tab, _, area, _| {
            if let Some(neighbor) = tab.neighbor(direction, area) {
                tab.zoomed = None;
                tab.root.swap(tab.focused(), neighbor, area);
            }
        });
    }

    /// Moves the focused pane to the `direction` edge of the tab, along its whole side.
    pub fn move_to_edge(&mut self, direction: Direction) {
        self.reshape(|tab, ids, _, _| {
            if tab.root.move_pane(tab.focused(), direction, None, ids) {
                tab.zoomed = None;
            }
        });
    }

    /// Moves a pane of the active tab to the `direction` side of another.
    pub fn move_pane(&mut self, id: PaneId, direction: Direction, anchor: PaneId) {
        self.reshape(|tab, ids, area, _| {
            let staying = tab.staying(area);
            if staying.contains(&id)
                && staying.contains(&anchor)
                && tab.root.move_pane(id, direction, Some(anchor), ids)
            {
                tab.zoomed = None;
            }
        });
    }

    /// Moves the divider nearest the focused pane by `amount` points in `direction`.
    pub fn resize(&mut self, direction: Direction, amount: f32) {
        self.reshape(|tab, _, area, config| {
            if tab.zoomed.is_none() {
                tab.root
                    .resize(tab.focused(), direction, amount, area, config.min_pane);
            }
        });
    }

    /// Zooms the focused pane to fill the tab, or back. The layout underneath doesn't change.
    pub fn toggle_zoom(&mut self) {
        self.edit(|tab, _, _, _| {
            tab.zoomed = if tab.zoomed.is_some() {
                None
            } else {
                Some(tab.focused())
            };
        });
    }

    /// Takes hold of a divider: it stops where it is.
    pub fn grab_divider(&mut self, divider: DividerId) {
        let (area, min, index) = (self.content, self.config.min_pane, self.active_index());
        self.tabs[index].root.drag(divider, None, area, min);
    }

    /// Puts a held divider at `position` along its split's axis, in window points. This is the
    /// one operation that moves something at once: the divider is under the pointer.
    pub fn drag_divider(&mut self, divider: DividerId, position: f32) {
        let (area, min, index) = (self.content, self.config.min_pane, self.active_index());
        self.tabs[index]
            .root
            .drag(divider, Some(position), area, min);
    }

    // Operations on tabs

    /// Runs an operation on the tabs, then makes up for whatever it moved at once.
    fn edit_tabs(&mut self, operation: impl FnOnce(&mut Self)) {
        let ids = |workspace: &Self| workspace.tabs.iter().map(|tab| tab.id).collect::<Vec<_>>();
        let old_active = self.active;
        let before: Vec<(TabId, Rect, f32)> = ids(self)
            .into_iter()
            .zip(self.homes())
            .zip(self.pages())
            .map(|((id, pill), page)| (id, pill, page))
            .collect();
        let indicator_before = self.indicator_rect();

        operation(self);

        // The row of tabs' panes is drawn relative to the active tab. With another tab active,
        // the camera takes the difference, so the row stays where it was and then slides.
        if self.active != old_active
            && let Some(old) = self.tabs.iter().position(|tab| tab.id == old_active)
        {
            let slots = self.slots();
            self.camera.shift(slots[self.active_index()] - slots[old]);
        }
        // Tabs that changed places stay where they were: in the tab bar, and in the row.
        let (homes, pages, active) = (self.homes(), self.pages(), self.active);
        for (index, tab) in self.tabs.iter_mut().enumerate() {
            tab.selected
                .set_target(if tab.id == active { 1.0 } else { 0.0 });
            let Some((_, old_home, old_page)) = before.iter().find(|(id, ..)| *id == tab.id) else {
                continue;
            };
            tab.bar_shift.shift(old_home.x - homes[index].x);
            // Panes that were out of view, and still are, were nowhere to be seen sliding from:
            // they're in their new place at once. Sliding there could take them right across
            // the view, behind the active tab's panes, when a tab trades places with it.
            if in_view(*old_page) || in_view(pages[index]) {
                tab.page_shift.shift(old_page - pages[index]);
            }
        }
        // The highlight stays where it was too, and heads for the active tab.
        let indicator = self.indicator_rect();
        self.indicator[0].shift(indicator_before.x - indicator.x);
        self.indicator[1].shift(indicator_before.w - indicator.w);
    }

    fn make_tab(&mut self) -> Tab {
        self.last_tab += 1;
        self.last_pane += 1;
        Tab::new(
            TabId(self.last_tab),
            PaneId(self.last_pane),
            Spring::from_to(0.0, 1.0),
        )
    }

    /// Opens a tab after the active one, and makes it the active one.
    pub fn new_tab(&mut self) -> TabId {
        let tab = self.make_tab();
        let id = tab.id;
        self.edit_tabs(|workspace| {
            workspace.tabs.insert(workspace.active_index() + 1, tab);
            workspace.active = id;
        });
        id
    }

    /// Closes the active tab. The next tab becomes the active one, or the previous one if it was
    /// the last. Closing the only tab opens a new one in its place.
    pub fn close_tab(&mut self) {
        // A tab that closes while it's dragged is let go of first.
        if self.held_tab() == Some(self.active) {
            self.release_tab(0.0);
        }
        let replacement = (self.tab_ids().len() == 1).then(|| self.make_tab());
        self.edit_tabs(|workspace| {
            let index = workspace.active_index();
            if let Some(tab) = replacement {
                workspace.tabs.insert(index + 1, tab);
            }
            let staying = |tab: &Tab| !tab.exiting;
            let next = workspace.tabs[index + 1..]
                .iter()
                .find(|tab| staying(tab))
                .or_else(|| {
                    workspace.tabs[..index]
                        .iter()
                        .rev()
                        .find(|tab| staying(tab))
                })
                .map(|tab| tab.id);
            if let Some(next) = next {
                workspace.tabs[index].exiting = true;
                workspace.tabs[index].presence.set_target(0.0);
                workspace.active = next;
            }
        });
    }

    /// Selects a live tab. Returns true even if it was already active.
    pub fn activate_tab(&mut self, id: TabId) -> bool {
        if self.active == id {
            return true;
        }
        if !self.tabs.iter().any(|tab| tab.id == id && !tab.exiting) {
            return false;
        }
        self.edit_tabs(|workspace| workspace.active = id);
        true
    }

    /// Makes the next tab the active one (or the previous one), wrapping round.
    pub fn next_tab(&mut self, forward: bool) {
        let tabs = self.tab_ids();
        if let Some(at) = tabs.iter().position(|id| *id == self.active) {
            let next = if forward {
                (at + 1) % tabs.len()
            } else {
                (at + tabs.len() - 1) % tabs.len()
            };
            self.activate_tab(tabs[next]);
        }
    }

    /// Makes the tab at `index` in the tab bar the active one, counting from 0.
    pub fn go_to_tab(&mut self, index: usize) {
        if let Some(id) = self.tab_ids().get(index) {
            self.activate_tab(*id);
        }
    }

    /// Moves the active tab one place along the tab bar.
    pub fn move_tab(&mut self, forward: bool) {
        let index = self.active_index();
        let other = if forward {
            (index + 1..self.tabs.len()).find(|&i| !self.tabs[i].exiting)
        } else {
            (0..index).rev().find(|&i| !self.tabs[i].exiting)
        };
        if let Some(other) = other {
            self.edit_tabs(|workspace| {
                let tab = workspace.tabs.remove(index);
                workspace.tabs.insert(other, tab);
            });
        }
    }

    // Dragging a tab along the tab bar

    /// Takes hold of a tab's pill, with the pointer at `pointer` along the tab bar. The pill
    /// stops where it is, even if it was on its way somewhere.
    pub fn grab_tab(&mut self, id: TabId, pointer: f32) {
        self.release_tab(0.0);
        let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.id == id && !tab.exiting)
        else {
            return;
        };
        let shown = self.shown_pills()[index];
        let drag = TabDrag {
            tab: id,
            grab: pointer - shown.x,
            pointer,
        };
        // Its home is under the pointer now. If that's not quite where it is (it was past the
        // end of the bar, say), it closes the difference on its spring.
        let home = self.held_x(&drag, shown.w);
        self.tab_drag = Some(drag);
        let tab = &mut self.tabs[index];
        tab.bar_shift = Spring::from_to(shown.x - home, 0.0);
        tab.lift.set_target(1.0);
    }

    /// Moves the pointer that holds a tab to `pointer` along the tab bar. The tab's pill goes
    /// with it at once, as far as the bar goes, and the tabs it passes make way on their springs.
    /// Returns how far the pill moved in points. Moving past an end of the bar adds no speed.
    pub fn drag_tab(&mut self, pointer: f32) -> f32 {
        let Some(drag) = self.tab_drag else {
            return 0.0;
        };
        let index = self
            .tabs
            .iter()
            .position(|tab| tab.id == drag.tab)
            .expect("the held tab exists");
        let width = self.pills()[index].w;
        let moved = TabDrag { pointer, ..drag };
        // Use the same bounds for both positions so resizing the bar can't throw the tab.
        let dx = self.held_x(&moved, width) - self.held_x(&drag, width);
        self.tab_drag = Some(moved);
        self.reorder_around_held_tab();
        dx
    }

    /// Lets go of the tab at its current position, with the given speed in points per second.
    pub fn release_tab(&mut self, velocity: f32) {
        let Some(drag) = self.tab_drag.take() else {
            return;
        };
        let Some(index) = self.tabs.iter().position(|tab| tab.id == drag.tab) else {
            return;
        };
        let place = self.pills()[index];
        let held = self.held_x(&drag, place.w);
        let tab = &mut self.tabs[index];
        // Its home is its place in the bar again: the difference goes into its offset.
        tab.bar_shift.shift(held - place.x);
        tab.bar_shift
            .set_velocity(tab.bar_shift.velocity() + velocity);
        tab.lift.set_target(0.0);
    }

    /// Puts the dragged tab in the place nearest to where it's held. A tab it passes trades
    /// places with it once it's half way across that tab.
    /// Returns whether a swap started new motion.
    fn reorder_around_held_tab(&mut self) -> bool {
        let mut swapped = false;
        for _ in 0..self.tabs.len() {
            let Some(drag) = &self.tab_drag else { break };
            let Some(index) = self.tabs.iter().position(|tab| tab.id == drag.tab) else {
                break;
            };
            let pills = self.pills();
            let x = self.held_x(drag, pills[index].w);
            // The room a tab takes in the bar: its pill and the gap after it.
            let room = |index: usize| {
                let presence = self.tabs[index].presence.value().clamp(0.0, 1.0);
                pills[index].w + self.config.tab_gap * presence
            };
            let other = if index > 0 && x < pills[index - 1].x + room(index - 1) / 2.0 {
                index - 1
            } else if index + 1 < pills.len() && x > pills[index].x + room(index + 1) / 2.0 {
                index + 1
            } else {
                break;
            };
            self.edit_tabs(|workspace| workspace.tabs.swap(index, other));
            swapped = true;
        }
        swapped
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    const BAR: Rect = Rect::new(80.0, 0.0, 920.0, 36.0);
    const CONTENT: Rect = Rect::new(4.0, 40.0, 992.0, 656.0);

    fn workspace() -> Workspace {
        let mut workspace = Workspace::default();
        workspace.set_bounds(BAR, CONTENT);
        workspace
    }

    fn settle(workspace: &mut Workspace) {
        let mut frames = 0;
        while workspace.tick(1.0 / 120.0) {
            frames += 1;
            assert!(frames < 5000, "never settled");
        }
    }

    /// Everything a frame draws, by what it is.
    fn drawn(workspace: &Workspace) -> HashMap<String, [f32; 4]> {
        let frame = workspace.frame();
        let mut drawn = HashMap::new();
        drawn.insert("indicator".to_string(), frame.indicator.components());
        for tab in &frame.tabs {
            drawn.insert(format!("pill {}", tab.id.0), tab.pill.components());
            if let Some(content) = &tab.content {
                drawn.insert(format!("ring {}", tab.id.0), content.ring.components());
                for pane in &content.panes {
                    drawn.insert(format!("pane {}", pane.id.0), pane.rect.components());
                    drawn.insert(
                        format!("pane {} looks", pane.id.0),
                        [pane.opacity, pane.focus, pane.zoom, 0.0],
                    );
                }
            }
        }
        drawn
    }

    /// Nothing that was on screen before an operation may be anywhere else right after it.
    fn assert_continuous(
        before: &HashMap<String, [f32; 4]>,
        after: &HashMap<String, [f32; 4]>,
        what: &str,
    ) {
        assert_within(before, after, 0.05, what);
    }

    fn assert_within(
        before: &HashMap<String, [f32; 4]>,
        after: &HashMap<String, [f32; 4]>,
        slack: f32,
        what: &str,
    ) {
        for (key, old) in before {
            let Some(new) = after.get(key) else {
                // Only something that had already shrunk to nothing may disappear.
                if key.starts_with("pane") && !key.ends_with("looks") {
                    assert!(
                        old[2] < 0.5 || old[3] < 0.5,
                        "{what}: {key} vanished at {old:?}"
                    );
                }
                continue;
            };
            for (old, new) in old.iter().zip(new) {
                assert!(
                    (old - new).abs() < slack,
                    "{what}: {key} jumped from {old} to {new}"
                );
            }
        }
    }

    /// For each tab with panes in view, how far its focus ring is from its focused pane.
    fn rings_off_their_panes(workspace: &Workspace) -> HashMap<u32, [f32; 4]> {
        let frame = workspace.frame();
        let mut rings = HashMap::new();
        for tab in &frame.tabs {
            let Some(content) = &tab.content else {
                continue;
            };
            let focused = workspace
                .tabs
                .iter()
                .find(|other| other.id == tab.id)
                .unwrap()
                .focused();
            let pane = content
                .panes
                .iter()
                .find(|pane| pane.id == focused)
                .unwrap()
                .rect;
            let (ring, pane) = (content.ring.components(), pane.components());
            rings.insert(tab.id.0, [0, 1, 2, 3].map(|side| ring[side] - pane[side]));
        }
        rings
    }

    /// The tabs with panes in view, in tab bar order.
    fn tabs_in_view(workspace: &Workspace) -> Vec<TabId> {
        let frame = workspace.frame();
        frame
            .tabs
            .iter()
            .filter(|tab| tab.content.is_some())
            .map(|tab| tab.id)
            .collect()
    }

    /// No tab is on its way in or out, and the row of tabs' panes isn't sliding.
    fn tabs_are_at_rest(workspace: &Workspace) -> bool {
        workspace.camera.is_settled()
            && workspace
                .tabs
                .iter()
                .all(|tab| !tab.exiting && tab.presence.is_settled() && tab.page_shift.is_settled())
    }

    struct Random(u64);

    impl Random {
        fn below(&mut self, limit: u32) -> u32 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((self.0 >> 33) as u32) % limit
        }

        fn direction(&mut self) -> Direction {
            Direction::ALL[self.below(4) as usize]
        }
    }

    fn random_operation(workspace: &mut Workspace, random: &mut Random) -> String {
        let direction = random.direction();
        let forward = random.below(2) == 0;
        match random.below(23) {
            17..=18 => {
                let tabs = workspace.frame().tabs;
                let tab = &tabs[random.below(tabs.len() as u32) as usize];
                let pointer = tab.pill.x + tab.pill.w * random.below(101) as f32 / 100.0;
                workspace.grab_tab(tab.id, pointer);
                format!("grab tab {}", tab.id.0)
            }
            19..=21 => {
                // Anywhere along the tab bar, and some way past its ends.
                let pointer = BAR.x - 150.0 + random.below(BAR.w as u32 + 300) as f32;
                workspace.drag_tab(pointer);
                format!("drag tab to {pointer}")
            }
            22 => {
                workspace.release_tab(0.0);
                "release tab".into()
            }
            0..=3 => {
                workspace.split(direction);
                format!("split {direction:?}")
            }
            4..=5 => {
                workspace.close_pane();
                "close pane".into()
            }
            6 => {
                workspace.focus(direction);
                format!("focus {direction:?}")
            }
            7 => {
                workspace.focus_next(forward);
                "focus next".into()
            }
            8 => {
                workspace.swap(direction);
                format!("swap {direction:?}")
            }
            9 => {
                workspace.move_to_edge(direction);
                format!("move to edge {direction:?}")
            }
            10 => {
                workspace.resize(direction, 60.0);
                format!("resize {direction:?}")
            }
            11 => {
                workspace.toggle_zoom();
                "zoom".into()
            }
            12 => {
                workspace.new_tab();
                "new tab".into()
            }
            13 => {
                workspace.close_tab();
                "close tab".into()
            }
            14 => {
                workspace.next_tab(forward);
                "next tab".into()
            }
            15 => {
                workspace.move_tab(forward);
                "move tab".into()
            }
            _ => {
                let panes = workspace.pane_ids();
                let pane = panes[random.below(panes.len() as u32) as usize];
                let anchor = panes[random.below(panes.len() as u32) as usize];
                workspace.move_pane(pane, direction, anchor);
                format!("move {pane:?} {direction:?} of {anchor:?}")
            }
        }
    }

    /// Once everything is at rest, the panes tile the tab exactly and the tree is tidy.
    fn assert_at_rest(workspace: &Workspace) {
        assert!(workspace.camera.is_settled());
        // Every tab's pill is in its place in the tab bar, with the highlight on the active one.
        let frame = workspace.frame();
        for (tab, place) in frame.tabs.iter().zip(workspace.pills()) {
            assert_eq!(tab.pill, place, "tab {:?}", tab.id);
            assert_eq!(tab.lift, 0.0);
            assert_eq!(tab.selected, if tab.active { 1.0 } else { 0.0 });
            if tab.active {
                assert_eq!(frame.indicator, tab.pill);
            }
        }
        for tab in &workspace.tabs {
            assert!(!tab.exiting);
            tab.root.assert_tidy(None);
            let live = tab.root.tiles(CONTENT, Mode::Live);
            let settled = tab.root.tiles(CONTENT, Mode::Settled);
            let mut covered = 0.0;
            for (live, target) in live.iter().zip(&settled) {
                assert!(!live.exiting);
                let shown = live.pane.shown(live.rect, CONTENT);
                if tab.zoomed != Some(live.pane.id) {
                    assert_eq!(shown, target.rect, "pane {:?}", live.pane.id);
                }
                assert!(
                    live.rect.w >= 1.0 && live.rect.h >= 1.0,
                    "pane {:?} has no room: {:?}",
                    live.pane.id,
                    live.rect
                );
                covered += live.rect.w * live.rect.h;
                for other in &settled {
                    if other.pane.id != target.pane.id {
                        let overlap_w = target.rect.right().min(other.rect.right())
                            - target.rect.x.max(other.rect.x);
                        let overlap_h = target.rect.bottom().min(other.rect.bottom())
                            - target.rect.y.max(other.rect.y);
                        assert!(overlap_w < 0.01 || overlap_h < 0.01, "panes overlap");
                    }
                }
            }
            let area = CONTENT.w * CONTENT.h;
            assert!(
                (covered - area).abs() < area * 1e-4,
                "panes cover {covered} of {area}"
            );
            let mut order = tab.focus_order.clone();
            order.sort();
            let mut panes: Vec<PaneId> = live.iter().map(|tile| tile.pane.id).collect();
            panes.sort();
            assert_eq!(order, panes, "the focus order is the tab's panes");
        }
    }

    #[test]
    fn no_operation_moves_anything_at_once() {
        for seed in 0..40 {
            let mut random = Random(seed);
            let mut workspace = workspace();
            for _ in 0..300 {
                let mut before = drawn(&workspace);
                let rings_before = rings_off_their_panes(&workspace);
                let quiet = tabs_are_at_rest(&workspace);
                let what = random_operation(&mut workspace, &mut random);
                let what = format!("seed {seed}, {what}");
                let after = |name: &str| what.contains(&format!(", {name}"));
                // Nothing that happens to tabs moves a focus ring against its pane.
                let tabs = ["new", "close", "next", "move", "grab", "drag", "release"];
                if tabs.iter().any(|verb| after(&format!("{verb} tab"))) {
                    let rings = rings_off_their_panes(&workspace);
                    for (tab, old) in &rings_before {
                        let Some(new) = rings.get(tab) else { continue };
                        for (old, new) in old.iter().zip(new) {
                            assert!(
                                (old - new).abs() < 0.05,
                                "{what}: tab {tab}'s ring moved against its pane, from {old} to {new}"
                            );
                        }
                    }
                }
                // Tabs trading places, with only the active tab's panes in view and nothing at
                // tab level moving, is no reason for another tab's panes to come into view.
                let only_trading = quiet
                    && ["move tab", "grab tab", "drag tab", "release tab"]
                        .iter()
                        .any(|name| after(name));
                let assert_alone = |workspace: &Workspace| {
                    if only_trading {
                        assert_eq!(
                            tabs_in_view(workspace),
                            [workspace.active_tab()],
                            "{what}: other tabs' panes came into view"
                        );
                    }
                };
                assert_alone(&workspace);
                // A dragged tab is the exception: it goes where the pointer goes, and the
                // highlight goes with it if it's the active tab.
                if after("drag tab")
                    && let Some(held) = workspace.held_tab()
                {
                    before.remove(&format!("pill {}", held.0));
                    if held == workspace.active_tab() {
                        before.remove("indicator");
                    }
                }
                assert_continuous(&before, &drawn(&workspace), &what);
                // Often no time at all passes before the next operation, sometimes a lot.
                for _ in 0..random.below(4) * random.below(12) {
                    // A tick of no time only tidies the tree, and lands springs that are within
                    // their precision of resting (a tenth of a point).
                    let before = drawn(&workspace);
                    workspace.tick(0.0);
                    assert_within(
                        &before,
                        &drawn(&workspace),
                        0.25,
                        &format!("tidying after {what}"),
                    );
                    assert_alone(&workspace);
                    workspace.tick(1.0 / 120.0);
                    assert_alone(&workspace);
                }
            }
            workspace.release_tab(0.0);
            settle(&mut workspace);
            assert_at_rest(&workspace);
        }
    }

    #[test]
    fn tidying_the_tree_moves_nothing() {
        // Stepping in tiny time steps, the tree gets tidied (children dropped, splits merged)
        // between frames that are nearly identical: nothing may move more than the springs do.
        for seed in 100..110 {
            let mut random = Random(seed);
            let mut workspace = workspace();
            for _ in 0..120 {
                random_operation(&mut workspace, &mut random);
                for _ in 0..random.below(200) {
                    let before = drawn(&workspace);
                    workspace.tick(1e-5);
                    let after = drawn(&workspace);
                    for (key, old) in &before {
                        if let Some(new) = after.get(key) {
                            for (old, new) in old.iter().zip(new) {
                                assert!(
                                    (old - new).abs() < 1.0,
                                    "seed {seed}: {key} jumped from {old} to {new}"
                                );
                            }
                        }
                    }
                    workspace.tick(1.0 / 240.0);
                }
            }
        }
    }

    #[test]
    fn a_split_opens_from_nothing_and_the_anchor_makes_room() {
        let mut workspace = workspace();
        let new = workspace.split(Direction::Right);
        let frame = workspace.frame();
        let panes = &frame.tabs[0].content.as_ref().unwrap().panes;
        let rect = |id: PaneId| panes.iter().find(|pane| pane.id == id).unwrap().rect;
        assert_eq!(rect(PaneId(1)), CONTENT.inset(4.0));
        assert_eq!(rect(new).w, 0.0);
        settle(&mut workspace);
        let frame = workspace.frame();
        let panes = &frame.tabs[0].content.as_ref().unwrap().panes;
        let rect = |id: PaneId| panes.iter().find(|pane| pane.id == id).unwrap().rect;
        assert_eq!(rect(PaneId(1)).w, CONTENT.w / 2.0 - 8.0);
        assert_eq!(rect(new).x, CONTENT.x + CONTENT.w / 2.0 + 4.0);
    }

    #[test]
    fn a_swap_keeps_both_edges_moving_even_inside_a_resizing_split() {
        for (open, back) in [
            (Direction::Right, Direction::Left),
            (Direction::Down, Direction::Up),
        ] {
            for nested in [false, true] {
                let mut w = workspace();
                if nested {
                    w.split(open);
                    w.finish_animations();
                    w.resize(back, 80.0);
                }
                let old = w.focused_pane();
                let new = w.split(open);
                // Measure screen edges immediately before and after the swap.
                // The velocities can differ slightly over this short interval
                // because the edge starts accelerating toward a new target.
                let dt = 0.0001;
                let edges = |w: &Workspace| {
                    let shown = drawn(w);
                    [old, new].map(|id| {
                        let [x, y, width, height] = shown[&format!("pane {}", id.0)];
                        [x, y, x + width, y + height]
                    })
                };
                w.tick(0.1 - dt);
                let preceding = edges(&w);
                w.tick(dt);
                let before = drawn(&w);
                let at = edges(&w);
                w.swap(back);
                assert_continuous(&before, &drawn(&w), "swap");
                let after = edges(&w);

                // Swapping back immediately cancels both velocity corrections.
                w.swap(open);
                for tile in w.tabs[0].root.tiles(CONTENT, Mode::Live) {
                    assert!(tile.pane.offset.iter().all(|s| s.velocity() == 0.0));
                }
                w.swap(back);
                w.tick(dt);
                let next = edges(&w);
                for pane in 0..2 {
                    for edge in 0..4 {
                        let initial = (at[pane][edge] - preceding[pane][edge]) / dt;
                        let final_speed = (next[pane][edge] - after[pane][edge]) / dt;
                        assert!(
                            (initial - final_speed).abs() < 20.,
                            "{open:?} nested {nested}, pane {pane}, edge {edge} moved at {initial} then {final_speed} pt/s"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn closing_a_pane_that_is_still_entering_turns_it_round() {
        let mut workspace = workspace();
        let new = workspace.split(Direction::Down);
        for _ in 0..12 {
            workspace.tick(1.0 / 120.0);
        }
        let height = |workspace: &Workspace| {
            let frame = workspace.frame();
            let panes = &frame.tabs[0].content.as_ref().unwrap().panes;
            panes
                .iter()
                .find(|pane| pane.id == new)
                .map(|pane| pane.rect.h)
        };
        let opening = height(&workspace).unwrap();
        assert!(
            opening > 10.0 && opening < CONTENT.h / 2.0 - 20.0,
            "{opening}"
        );
        workspace.close_pane();
        assert_eq!(height(&workspace), Some(opening));
        // It was still growing, so it grows a little more before it turns round.
        workspace.tick(1.0 / 120.0);
        assert!(height(&workspace).unwrap() > opening);
        settle(&mut workspace);
        assert_eq!(height(&workspace), None);
        assert_eq!(workspace.pane_ids(), vec![PaneId(1)]);
        assert_at_rest(&workspace);
    }

    #[test]
    fn splits_of_one_axis_become_siblings() {
        let mut workspace = workspace();
        workspace.split(Direction::Right);
        workspace.split(Direction::Right);
        workspace.split(Direction::Right);
        settle(&mut workspace);
        let Node::Split(split) = &workspace.tabs[0].root else {
            panic!("not a split")
        };
        assert_eq!(split.children.len(), 4);
        let widths: Vec<f32> = workspace.tabs[0]
            .root
            .tiles(CONTENT, Mode::Live)
            .iter()
            .map(|tile| tile.rect.w)
            .collect();
        assert_eq!(
            widths,
            [
                CONTENT.w / 2.0,
                CONTENT.w / 4.0,
                CONTENT.w / 8.0,
                CONTENT.w / 8.0
            ]
        );
    }

    #[test]
    fn editing_a_same_axis_split_does_not_depend_on_when_it_settles() {
        for direction in Direction::ALL {
            let across = match direction.axis() {
                Axis::Horizontal => Direction::Down,
                Axis::Vertical => Direction::Right,
            };
            for close in [true, false] {
                let run = |wait: Option<f32>| {
                    let mut w = workspace();
                    for _ in 0..2 {
                        w.split(direction);
                        match wait {
                            Some(dt) => {
                                w.tick(dt);
                            }
                            None => w.finish_animations(),
                        }
                    }
                    let before = drawn(&w);
                    if close {
                        w.close_pane();
                    } else {
                        w.move_to_edge(across);
                    }
                    assert_continuous(&before, &drawn(&w), "editing a split");
                    settle(&mut w);
                    assert_at_rest(&w);
                    drawn(&w)
                };
                let expected = run(None);
                for delay in [0., 0.035, 0.15, 0.35] {
                    assert_within(&expected, &run(Some(delay)), 0.01, "settled panes");
                }
            }
        }
    }

    #[test]
    fn editing_a_temporary_group_has_the_same_result_at_any_speed() {
        use Direction::{Down, Left, Right};
        let split: fn(&mut Workspace) = |w| {
            w.split(Right);
        };
        let edge: fn(&mut Workspace) = |w| w.move_to_edge(Right);
        let down: fn(&mut Workspace) = |w| {
            w.split(Down);
        };
        let left: fn(&mut Workspace) = |w| {
            w.split(Left);
        };
        let previous: fn(&mut Workspace) = |w| w.focus_next(false);
        let close = Workspace::close_pane;
        let resize: fn(&mut Workspace) = |w| w.resize(Right, 48.);
        let beside: fn(&mut Workspace) = |w| w.move_pane(w.focused_pane(), Left, PaneId(1));
        for commands in [
            &[split, split, edge, edge][..],
            &[split, split, edge, resize],
            &[split, down, left, previous, close, close],
            &[split, down, left, previous, close, beside],
            &[split, down, left, previous, edge, resize],
        ] {
            let run = |delay: Option<f32>| {
                let mut w = workspace();
                for command in commands {
                    let before = drawn(&w);
                    command(&mut w);
                    assert_continuous(&before, &drawn(&w), "edit during a merge");
                    if let Some(dt) = delay {
                        w.tick(dt);
                    } else {
                        w.finish_animations();
                    }
                }
                settle(&mut w);
                assert_at_rest(&w);
                drawn(&w)
            };
            let expected = run(None);
            for delay in [0., 0.035, 0.15, 0.35] {
                assert_within(&expected, &run(Some(delay)), 0.01, "settled groups");
            }
        }
    }

    #[test]
    fn focus_goes_to_the_neighbor_most_recently_focused() {
        let mut workspace = workspace();
        let right = workspace.split(Direction::Right);
        let below = workspace.split(Direction::Down);
        assert_eq!(workspace.focused_pane(), below);
        // Directions work on the settled layout, so they don't wait for the motion.
        workspace.focus(Direction::Left);
        assert_eq!(workspace.focused_pane(), PaneId(1));
        workspace.focus(Direction::Right);
        assert_eq!(workspace.focused_pane(), below);
        workspace.focus(Direction::Up);
        assert_eq!(workspace.focused_pane(), right);
        workspace.focus(Direction::Left);
        workspace.focus(Direction::Right);
        assert_eq!(workspace.focused_pane(), right);
        workspace.focus(Direction::Up);
        assert_eq!(workspace.focused_pane(), right);
    }

    #[test]
    fn closing_a_pane_focuses_the_one_before_it() {
        let mut workspace = workspace();
        let second = workspace.split(Direction::Right);
        workspace.split(Direction::Down);
        workspace.close_pane();
        assert_eq!(workspace.focused_pane(), second);
        workspace.close_pane();
        assert_eq!(workspace.focused_pane(), PaneId(1));
    }

    #[test]
    fn closing_the_last_pane_closes_the_tab() {
        let mut workspace = workspace();
        let first = workspace.active_tab();
        let second = workspace.new_tab();
        workspace.close_pane();
        assert_eq!(workspace.active_tab(), first);
        assert_eq!(workspace.tab_ids(), vec![first]);
        // The only tab is replaced by a new one.
        workspace.close_pane();
        assert_ne!(workspace.active_tab(), first);
        assert_ne!(workspace.active_tab(), second);
        settle(&mut workspace);
        assert_eq!(workspace.tabs.len(), 1);
        assert_at_rest(&workspace);
    }

    #[test]
    fn a_dragged_divider_is_under_the_pointer() {
        let mut workspace = workspace();
        workspace.split(Direction::Right);
        workspace.split(Direction::Down);
        settle(&mut workspace);
        let frame = workspace.frame();
        let dividers = &frame.tabs[0].content.as_ref().unwrap().dividers;
        assert_eq!(dividers.len(), 2);
        let sideways = dividers
            .iter()
            .find(|divider| divider.axis == Axis::Horizontal)
            .unwrap();
        workspace.grab_divider(sideways.id);
        workspace.drag_divider(sideways.id, 300.0);
        assert!(!workspace.tick(0.0), "a drag leaves nothing moving");
        let frame = workspace.frame();
        let content = frame.tabs[0].content.as_ref().unwrap();
        let moved = content
            .dividers
            .iter()
            .find(|divider| divider.id == sideways.id)
            .unwrap();
        assert_eq!(moved.rect.x + moved.rect.w / 2.0, 300.0);
        // It stops short of squeezing a pane out.
        workspace.drag_divider(sideways.id, 0.0);
        let frame = workspace.frame();
        let first = frame.tabs[0]
            .content
            .as_ref()
            .unwrap()
            .panes
            .iter()
            .find(|pane| pane.id == PaneId(1))
            .unwrap()
            .rect;
        assert_eq!(first.w, workspace.config().min_pane - 8.0);
    }

    #[test]
    fn resizing_adds_up_while_it_moves() {
        let mut workspace = workspace();
        workspace.split(Direction::Right);
        settle(&mut workspace);
        workspace.focus(Direction::Left);
        for _ in 0..3 {
            workspace.resize(Direction::Right, 50.0);
            workspace.tick(1.0 / 120.0);
        }
        settle(&mut workspace);
        let tiles = workspace.tabs[0].root.tiles(CONTENT, Mode::Live);
        assert!(
            (tiles[0].rect.w - (CONTENT.w / 2.0 + 150.0)).abs() < 0.01,
            "{:?}",
            tiles[0].rect
        );
    }

    #[test]
    fn zoom_fills_the_tab_and_leaves_the_layout_alone() {
        let mut workspace = workspace();
        let right = workspace.split(Direction::Right);
        workspace.toggle_zoom();
        settle(&mut workspace);
        let frame = workspace.frame();
        let content = frame.tabs[0].content.as_ref().unwrap();
        let zoomed = content.panes.last().unwrap();
        assert_eq!((zoomed.id, zoomed.rect), (right, CONTENT.inset(4.0)));
        assert_eq!(content.panes[0].opacity, 0.0);
        assert!(content.dividers.is_empty());
        workspace.toggle_zoom();
        settle(&mut workspace);
        assert_at_rest(&workspace);
    }

    #[test]
    fn a_new_tab_slides_in_and_the_old_one_slides_back() {
        let mut workspace = workspace();
        let first = workspace.active_tab();
        let second = workspace.new_tab();
        let frame = workspace.frame();
        // At first nothing has moved: the new tab is a page away and has no width in the bar.
        assert_eq!(
            frame.tabs[0].content.as_ref().unwrap().panes[0].rect,
            CONTENT.inset(4.0)
        );
        assert!(frame.tabs[1].content.is_none());
        assert_eq!(frame.tabs[1].pill.w, 0.0);
        assert_eq!(frame.indicator, frame.tabs[0].pill);
        for _ in 0..10 {
            workspace.tick(1.0 / 120.0);
        }
        // Going back mid-slide carries on from where the row of tabs is.
        let before = drawn(&workspace);
        workspace.activate_tab(first);
        assert_continuous(&before, &drawn(&workspace), "going back");
        settle(&mut workspace);
        let frame = workspace.frame();
        assert_eq!(
            frame.tabs[0].content.as_ref().unwrap().panes[0].rect,
            CONTENT.inset(4.0)
        );
        assert!(frame.tabs[1].content.is_none());
        assert_eq!(frame.indicator, frame.tabs[0].pill);
        assert_eq!(workspace.tab_ids(), vec![first, second]);
    }

    #[test]
    fn moving_a_pane_to_an_edge_makes_it_one_more_column() {
        let mut workspace = workspace();
        workspace.split(Direction::Right);
        let third = workspace.split(Direction::Right);
        settle(&mut workspace);
        workspace.move_to_edge(Direction::Left);
        settle(&mut workspace);
        assert_eq!(workspace.pane_ids()[0], third);
        let tiles = workspace.tabs[0].root.tiles(CONTENT, Mode::Live);
        assert!((tiles[0].rect.w - CONTENT.w / 3.0).abs() < 0.01);
        assert_at_rest(&workspace);
    }

    /// Three tabs at rest, with the last one active.
    fn three_tabs() -> Workspace {
        let mut workspace = workspace();
        workspace.new_tab();
        workspace.new_tab();
        settle(&mut workspace);
        workspace
    }

    fn pill(workspace: &Workspace, id: u32) -> Rect {
        let frame = workspace.frame();
        frame
            .tabs
            .iter()
            .find(|tab| tab.id == TabId(id))
            .unwrap()
            .pill
    }

    fn order(workspace: &Workspace) -> Vec<u32> {
        workspace.tab_ids().iter().map(|id| id.0).collect()
    }

    #[test]
    fn finishing_removes_exits_and_lands_even_the_slowest_springs() {
        let mut workspace = workspace();
        workspace.split(Direction::Right);
        workspace.split(Direction::Down);
        workspace.new_tab();
        settle(&mut workspace);

        let slow = SpringParams::new(10_000.0, 0.0);
        workspace.config.panes = slow;
        workspace.config.tabs = slow;
        workspace.close_tab();
        workspace.close_pane();
        workspace.resize(Direction::Left, 60.0);
        workspace.swap(Direction::Left);
        workspace.toggle_zoom();
        workspace.finish_animations();

        let frame = workspace.frame();
        assert_eq!(frame.tabs.len(), 1);
        let content = frame.tabs[0].content.as_ref().unwrap();
        assert_eq!(content.panes.len(), 2);
        let zoomed = content.panes.last().unwrap();
        assert_eq!(zoomed.id, workspace.focused_pane());
        assert_eq!(zoomed.rect, CONTENT.inset(4.0));
        assert_eq!(content.ring, zoomed.rect);
        assert_eq!((zoomed.focus, zoomed.zoom, zoomed.opacity), (1.0, 1.0, 1.0));
        assert_at_rest(&workspace);
        assert!(!workspace.tick(0.0));

        // Closing the last tab creates a replacement.
        workspace.close_tab();
        workspace.finish_animations();
        assert_eq!(workspace.frame().tabs.len(), 1);
        assert_ne!(workspace.active_tab(), frame.tabs[0].id);
        assert_at_rest(&workspace);
    }

    #[test]
    fn finishing_reorders_a_held_tab_at_the_final_width_in_one_frame() {
        let mut workspace = three_tabs();
        workspace.set_bounds(Rect::new(BAR.x, BAR.y, 360.0, BAR.h), CONTENT);
        let grab = BAR.x + 10.0;
        workspace.grab_tab(TabId(1), grab);
        // 75 points crosses half a slot with three tabs, but not with two.
        workspace.drag_tab(grab + 75.0);
        assert_eq!(order(&workspace), [2, 1, 3]);
        workspace.close_tab();
        workspace.finish_animations();
        assert_eq!(order(&workspace), [1, 2]);
        assert_eq!(workspace.held_tab(), Some(TabId(1)));
        let frame = workspace.frame();
        assert_eq!(frame.tabs[0].lift, 1.0);
        assert_eq!(frame.tabs[0].pill.x, BAR.x + 75.0);
        assert_eq!(frame.indicator, frame.tabs[0].pill);
        assert_eq!(frame.tabs[1].pill, workspace.pills()[1]);

        workspace.drag_tab(grab + 90.0);
        workspace.finish_animations();
        assert_eq!(order(&workspace), [2, 1]);
        workspace.release_tab(0.0);
        workspace.finish_animations();
        assert_at_rest(&workspace);
        assert!(!workspace.tick(0.0));
    }

    #[test]
    fn a_dragged_tab_is_under_the_pointer_and_the_others_make_way() {
        let mut workspace = three_tabs();
        let places: Vec<Rect> = (1..=3).map(|id| pill(&workspace, id)).collect();
        let step = places[1].x - places[0].x;
        // Taking hold of it moves nothing.
        let pointer = places[2].x + 30.0;
        workspace.grab_tab(TabId(3), pointer);
        assert_eq!(pill(&workspace, 3), places[2]);
        // Less than half way across its neighbour, the order stays.
        workspace.drag_tab(pointer - step * 0.4);
        assert_eq!(pill(&workspace, 3).x, places[2].x - step * 0.4);
        assert_eq!(order(&workspace), [1, 2, 3]);
        // Past half way, they trade places, and the neighbour hasn't moved yet.
        workspace.drag_tab(pointer - step * 0.6);
        assert_eq!(order(&workspace), [1, 3, 2]);
        assert_eq!(pill(&workspace, 2), places[1]);
        assert_eq!(pill(&workspace, 1), places[0]);
        // Then it slides into the place the dragged tab left, while that one stays held.
        workspace.tick(1.0 / 120.0);
        assert!(pill(&workspace, 2).x > places[1].x);
        for _ in 0..600 {
            workspace.tick(1.0 / 120.0);
        }
        assert_eq!(pill(&workspace, 2), places[2]);
        assert_eq!(pill(&workspace, 3).x, places[2].x - step * 0.6);
        // It goes as far as the tab bar does, and no further.
        let before = pill(&workspace, 3).x;
        assert_eq!(workspace.drag_tab(-500.0), BAR.x - before);
        assert_eq!(workspace.drag_tab(-1000.0), 0.0);
        assert_eq!(pill(&workspace, 3).x, BAR.x);
        assert_eq!(order(&workspace), [3, 1, 2]);
        assert_eq!(workspace.drag_tab(5000.0), BAR.w - places[2].w);
        assert_eq!(workspace.drag_tab(6000.0), 0.0);
        assert_eq!(pill(&workspace, 3).right(), BAR.right());
        assert_eq!(order(&workspace), [1, 2, 3]);
        // The highlight is on it the whole time: it's the active tab.
        assert_eq!(workspace.frame().indicator, pill(&workspace, 3));
        workspace.release_tab(0.0);
        settle(&mut workspace);
        assert_at_rest(&workspace);
    }

    #[test]
    fn a_tab_that_is_let_go_keeps_its_speed() {
        let mut workspace = three_tabs();
        let place = pill(&workspace, 1);
        workspace.activate_tab(TabId(1));
        settle(&mut workspace);
        // Dragged to the right at 600 points a second, but not far enough to pass a tab.
        let pointer = place.x + 20.0;
        workspace.grab_tab(TabId(1), pointer);
        for frame in 1..=12 {
            workspace.drag_tab(pointer + 5.0 * frame as f32);
            workspace.tick(1.0 / 120.0);
        }
        let held = pill(&workspace, 1).x;
        assert_eq!(held, place.x + 60.0);
        workspace.release_tab(600.0);
        // Nothing moves at the moment it's let go.
        assert_eq!(pill(&workspace, 1).x, held);
        assert_eq!(order(&workspace), [1, 2, 3]);
        // Its place is behind it, but it carries on the way it was going before it turns back.
        workspace.tick(1.0 / 120.0);
        assert!(pill(&workspace, 1).x > held + 1.0);
        settle(&mut workspace);
        assert_eq!(pill(&workspace, 1), place);
        assert_at_rest(&workspace);
    }

    #[test]
    fn a_tab_can_be_caught_while_it_slides() {
        let mut workspace = three_tabs();
        let place = pill(&workspace, 3);
        workspace.grab_tab(TabId(3), place.x + 10.0);
        workspace.drag_tab(place.x - 250.0);
        workspace.release_tab(0.0);
        for _ in 0..8 {
            workspace.tick(1.0 / 120.0);
        }
        // Part of the way to its place, it's caught: it stops there, under the pointer.
        let sliding = pill(&workspace, 3);
        workspace.grab_tab(TabId(3), sliding.x + 40.0);
        assert_eq!(pill(&workspace, 3), sliding);
        workspace.tick(1.0 / 120.0);
        assert_eq!(pill(&workspace, 3), sliding);
        workspace.drag_tab(sliding.x + 40.0 + 7.0);
        assert_eq!(pill(&workspace, 3).x, sliding.x + 7.0);
    }

    #[test]
    fn a_drag_goes_on_while_tabs_open_close_and_switch() {
        let mut workspace = three_tabs();
        let place = pill(&workspace, 3);
        let pointer = place.x + 10.0;
        workspace.grab_tab(TabId(3), pointer);
        workspace.drag_tab(pointer - 40.0);
        let held = pill(&workspace, 3).x;
        // A new tab opens beside it and becomes the active one. The dragged tab stays put, even
        // as the tabs get narrower to fit a fourth.
        let fourth = workspace.new_tab();
        assert_eq!(workspace.held_tab(), Some(TabId(3)));
        for _ in 0..40 {
            workspace.tick(1.0 / 120.0);
            assert_eq!(pill(&workspace, 3).x, held);
        }
        // Switching tabs from the keyboard moves the highlight, not the dragged tab.
        workspace.next_tab(false);
        assert_ne!(workspace.active_tab(), fourth);
        assert_eq!(pill(&workspace, 3).x, held);
        // Another tab closing doesn't let go of it.
        workspace.activate_tab(fourth);
        workspace.close_tab();
        assert_eq!(workspace.held_tab(), Some(TabId(3)));
        for _ in 0..600 {
            workspace.tick(1.0 / 120.0);
        }
        assert_eq!(pill(&workspace, 3).x, held);
        // Closing the dragged tab itself does.
        workspace.activate_tab(TabId(3));
        workspace.close_tab();
        assert_eq!(workspace.held_tab(), None);
        workspace.drag_tab(0.0);
        settle(&mut workspace);
        assert_eq!(order(&workspace), [1, 2]);
        assert_at_rest(&workspace);
    }

    #[test]
    fn a_ring_stays_on_its_pane_whatever_tabs_do() {
        // Four tabs. The first has two panes, with the ring on the left one.
        let mut workspace = workspace();
        workspace.split(Direction::Right);
        workspace.focus(Direction::Left);
        for _ in 0..3 {
            workspace.new_tab();
        }
        workspace.activate_tab(TabId(1));
        settle(&mut workspace);
        let ring = workspace.frame().tabs[0].content.as_ref().unwrap().ring;
        assert_eq!(
            ring,
            Rect::new(CONTENT.x, CONTENT.y, CONTENT.w / 2.0, CONTENT.h).inset(4.0)
        );

        // While tabs trade places, nothing happens below the tab bar: the active tab's ring
        // stays where it is, and no other tab's panes or ring pass through.
        let still = |workspace: &mut Workspace, what: &str| {
            for _ in 0..240 {
                workspace.tick(1.0 / 120.0);
                assert_eq!(tabs_in_view(workspace), [TabId(1)], "{what}");
                let frame = workspace.frame();
                let tab = frame.tabs.iter().find(|tab| tab.active).unwrap();
                assert_eq!(tab.content.as_ref().unwrap().ring, ring, "{what}");
            }
        };
        let place = pill(&workspace, 1);
        let step = pill(&workspace, 2).x - place.x;
        workspace.grab_tab(TabId(1), place.x + 20.0);
        workspace.drag_tab(place.x + 20.0 + step * 0.7);
        assert_eq!(order(&workspace), [2, 1, 3, 4]);
        still(&mut workspace, "dragged past a tab");
        workspace.drag_tab(place.x + 20.0 + step * 2.7);
        assert_eq!(order(&workspace), [2, 3, 4, 1]);
        still(&mut workspace, "dragged to the end");
        workspace.drag_tab(place.x + 20.0);
        workspace.release_tab(0.0);
        assert_eq!(order(&workspace), [1, 2, 3, 4]);
        still(&mut workspace, "dragged back");
        workspace.move_tab(true);
        still(&mut workspace, "moved by a key");
        workspace.move_tab(false);
        still(&mut workspace, "moved back by a key");

        // When the active tab changes, the row of tabs slides, and each ring goes with its panes.
        let mut seen_together = 0;
        let mut travels = |workspace: &mut Workspace, what: &str| {
            for _ in 0..240 {
                workspace.tick(1.0 / 120.0);
                let rings = rings_off_their_panes(workspace);
                seen_together = seen_together.max(rings.len());
                for (tab, off) in rings {
                    assert_eq!(off, [0.0; 4], "{what}: tab {tab}'s ring is off its pane");
                }
            }
        };
        workspace.next_tab(true);
        travels(&mut workspace, "the next tab");
        workspace.activate_tab(TabId(4));
        travels(&mut workspace, "a tab two along");
        workspace.next_tab(true);
        workspace.next_tab(false);
        workspace.move_tab(false);
        travels(&mut workspace, "switched and moved at once");
        assert!(
            seen_together > 1,
            "tabs slide past each other when the active one changes"
        );
        assert_at_rest(&workspace);
    }

    /// Holds a key down for `seconds`. It repeats `rate` times a second, starting at once, and
    /// `press` is what each repeat does. `after_frame` sees every frame, 120 of them a second.
    fn hold(
        workspace: &mut Workspace,
        rate: f32,
        seconds: f32,
        mut press: impl FnMut(&mut Workspace),
        mut after_frame: impl FnMut(&Workspace),
    ) {
        let (mut time, mut next) = (0.0, 0.0);
        while time < seconds {
            while time >= next {
                press(workspace);
                next += 1.0 / rate;
            }
            workspace.tick(1.0 / 120.0);
            time += 1.0 / 120.0;
            after_frame(workspace);
        }
    }

    /// Which tab the panes in view belong to, and which tab the tab bar's highlight is on, as
    /// places along the tab bar: 0 is the first tab, and 1.5 is half way from the second to the
    /// third.
    fn looking_at(workspace: &Workspace) -> (f32, f32) {
        let active = workspace.active_index();
        let panes = workspace.slots()[active] - workspace.pages()[active];
        let frame = workspace.frame();
        let step = frame.tabs[1].pill.x - frame.tabs[0].pill.x;
        (panes, (frame.indicator.x - frame.tabs[0].pill.x) / step)
    }

    /// The tab bar keys a held key gets to press again: only once the view has caught up.
    fn held_next_tab(workspace: &mut Workspace, forward: bool) {
        if workspace.shows_active_tab() {
            workspace.next_tab(forward);
        }
    }

    #[test]
    fn a_held_key_steps_through_the_tabs_as_fast_as_they_can_be_shown() {
        const TABS: u32 = 5;
        for rate in [8.0, 12.0, 30.0, 60.0, 120.0] {
            for forward in [true, false] {
                let what = format!("{rate} repeats a second, forward: {forward}");
                let mut workspace = workspace();
                for _ in 1..TABS {
                    workspace.new_tab();
                }
                workspace.activate_tab(TabId(1));
                settle(&mut workspace);

                // The tabs the view has shown, in turn: the active tab, each time its panes
                // were more than half way in.
                let mut shown = vec![1];
                let mut last = 0.0;
                hold(
                    &mut workspace,
                    rate,
                    4.0,
                    |workspace| held_next_tab(workspace, forward),
                    |workspace| {
                        // The highlight is on the tab whose panes are in view.
                        let (panes, highlight) = looking_at(workspace);
                        assert!(
                            (panes - highlight).abs() < 0.02,
                            "{what}: the panes are tab {panes}'s, and the highlight is on {highlight}"
                        );
                        let active = workspace.active_tab().0;
                        if workspace.shows_active_tab() && shown.last() != Some(&active) {
                            shown.push(active);
                        }
                        // In tabs a second. The way the key goes, it's a glide of under twice
                        // one switch's top speed. The other way is the wrap, from one end of
                        // the row to the other: as fast as going there in one go, and no faster.
                        let speed = (panes - last) * 120.0 * if forward { 1.0 } else { -1.0 };
                        last = panes;
                        assert!(speed < 10.0, "{what}: gliding at {speed} tabs a second");
                        assert!(
                            speed > -6.0 * (TABS - 1) as f32,
                            "{what}: wrapping at {speed}"
                        );
                    },
                );
                // It showed every tab in turn, round and round, and kept moving on.
                for pair in shown.windows(2) {
                    let next = if forward {
                        pair[0] % TABS + 1
                    } else {
                        (pair[0] + TABS - 2) % TABS + 1
                    };
                    assert_eq!(pair[1], next, "{what}: it showed {shown:?}");
                }
                assert!(
                    shown.len() > 2 * TABS as usize,
                    "{what}: it showed {shown:?}"
                );

                // Let go, it comes to rest on the tab that was active then.
                let active = workspace.active_tab();
                settle(&mut workspace);
                assert_eq!(workspace.active_tab(), active);
                let place = workspace
                    .tab_ids()
                    .iter()
                    .position(|id| *id == active)
                    .unwrap() as f32;
                assert_eq!(looking_at(&workspace), (place, place), "{what}");
                assert_at_rest(&workspace);
            }
        }
    }

    #[test]
    fn a_held_key_steps_through_the_panes_as_fast_as_the_ring_gets_there() {
        for rate in [12.0, 30.0, 120.0] {
            for forward in [true, false] {
                // Four panes in a grid.
                let mut workspace = workspace();
                workspace.split(Direction::Right);
                workspace.split(Direction::Down);
                workspace.focus(Direction::Left);
                workspace.split(Direction::Down);
                settle(&mut workspace);
                let panes = workspace.pane_ids();

                let mut ringed = vec![workspace.focused_pane()];
                hold(
                    &mut workspace,
                    rate,
                    3.0,
                    |workspace| {
                        if workspace.ring_is_on_focused_pane() {
                            workspace.focus_next(forward);
                        }
                    },
                    |workspace| {
                        let focused = workspace.focused_pane();
                        if workspace.ring_is_on_focused_pane() && ringed.last() != Some(&focused) {
                            ringed.push(focused);
                        }
                    },
                );
                // The ring got to every pane in turn.
                for pair in ringed.windows(2) {
                    let at = panes.iter().position(|id| *id == pair[0]).unwrap();
                    let next = if forward { (at + 1) % 4 } else { (at + 3) % 4 };
                    assert_eq!(
                        pair[1], panes[next],
                        "{rate} repeats a second: it ringed {ringed:?}"
                    );
                }
                assert!(
                    ringed.len() > 8,
                    "{rate} repeats a second: it ringed {ringed:?}"
                );

                settle(&mut workspace);
                assert_eq!(rings_off_their_panes(&workspace)[&1], [0.0; 4]);
                assert_at_rest(&workspace);
            }
        }
    }

    #[test]
    fn held_keys_that_run_into_an_end_take_every_repeat() {
        for rate in [30.0, 120.0] {
            // Going to a tab over and over is going there once.
            let mut once = three_tabs();
            let mut held = three_tabs();
            once.go_to_tab(0);
            hold(&mut once, rate, 1.0, |_| {}, |_| {});
            let mut frames = Vec::new();
            hold(
                &mut held,
                rate,
                1.0,
                |held| held.go_to_tab(0),
                |held| frames.push(drawn(held)),
            );
            assert_eq!(drawn(&once), drawn(&held));
            assert!(!held.tick(0.0), "nothing is left moving");

            // Moving a tab along the bar stops at the end of it, and only ever goes that way.
            let mut bar = three_tabs();
            bar.activate_tab(TabId(1));
            settle(&mut bar);
            let mut last = pill(&bar, 1).x;
            hold(
                &mut bar,
                rate,
                1.0,
                |bar| bar.move_tab(true),
                |bar| {
                    let x = pill(bar, 1).x;
                    // A spring that isn't quite critically damped comes back a little.
                    assert!(x > last - 2.0, "the tab went back from {last} to {x}");
                    last = x;
                    assert_eq!(tabs_in_view(bar), [TabId(1)]);
                },
            );
            settle(&mut bar);
            assert_eq!(order(&bar), [2, 3, 1]);
            assert_at_rest(&bar);

            // Resizing stops at the smallest a pane gets, and only ever goes that way.
            let mut split = workspace();
            split.split(Direction::Right);
            settle(&mut split);
            let width = |workspace: &Workspace| {
                let frame = workspace.frame();
                let panes = &frame.tabs[0].content.as_ref().unwrap().panes;
                panes
                    .iter()
                    .find(|pane| pane.id == PaneId(1))
                    .unwrap()
                    .rect
                    .w
            };
            let mut last = width(&split);
            hold(
                &mut split,
                rate,
                1.5,
                |workspace| workspace.resize(Direction::Left, 48.0),
                |workspace| {
                    let now = width(workspace);
                    assert!(now < last + 2.0, "the pane grew back from {last} to {now}");
                    last = now;
                },
            );
            settle(&mut split);
            assert_eq!(width(&split), split.config().min_pane - 8.0);
            assert_at_rest(&split);
        }
    }
}
