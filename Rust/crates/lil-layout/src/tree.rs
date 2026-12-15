//! A tab's split tree: panes at the leaves, and splits that divide a rectangle among children.
//!
//! The tree is the layout *and* its motion. Every child of a split has two springs:
//!
//! - `weight`: its share of the split, next to its siblings;
//! - `presence`: 0 while it isn't there, 1 once it is.
//!
//! A child's size is its `weight × presence` over the sum of its siblings'. So a pane that enters
//! (presence 0 → 1) grows out of nothing while its siblings make room, and one that leaves
//! (presence → 0) gives its room back, and the panes always tile the tab exactly, whatever the
//! springs are doing. Interrupting is just giving a spring another target.
//!
//! The tree only changes shape at moments when that can't be seen:
//!
//! - a split divides the anchor's share directly on the same axis, or wraps it on the other;
//! - a child that has left is dropped once its presence has settled on 0;
//! - a split left with one child is replaced by it;
//! - a split nested in a split of the same axis is merged into it once its children are at rest.
//!
//! Operations that do move panes at once (swap, move) are made continuous one level up, by the
//! tab: see `Pane::offset`.

use lil_motion::{Spring, SpringParams};

use crate::Step;
use crate::{Axis, Direction, Rect};

/// How close to its target a 0-to-1 spring has to be to rest. It gets multiplied by a length in
/// points, so this is far below a pixel.
pub(crate) const UNIT_PRECISION: f32 = 1e-4;
/// The same, for a spring in points.
pub(crate) const POINT_PRECISION: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PaneId(pub u32);

/// The divider after one child of a split, up to the next child that's staying.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DividerId(u64);

#[derive(Clone, Copy, Debug)]
pub(crate) struct Pane {
    pub id: PaneId,
    /// How far what's on screen is from the pane's place in the layout: x, y, width, height.
    /// At rest it's zero. When an operation moves the pane's place at once, the tab adds the
    /// difference here, so the pane stays where it was on screen and glides to its new place.
    pub offset: [Spring; 4],
    /// 0 when the pane isn't there, 1 when it is. It's the pane's own, not worked out from the
    /// presences above it in the tree, so that it survives the tree changing shape.
    pub opacity: Spring,
    /// 1 while the pane is zoomed to fill the tab.
    pub zoom: Spring,
    /// 1 while the pane has focus.
    pub focus: Spring,
}

impl Pane {
    /// A pane that's there already.
    pub fn new(id: PaneId) -> Self {
        Self {
            id,
            offset: [Spring::at(0.0); 4],
            opacity: Spring::at(1.0),
            zoom: Spring::at(0.0),
            focus: Spring::at(0.0),
        }
    }

    /// A pane that's about to appear.
    pub fn entering(id: PaneId) -> Self {
        Self {
            opacity: Spring::from_to(0.0, 1.0),
            ..Self::new(id)
        }
    }

    /// Where the pane is drawn, given its place in the layout and the tab's whole area.
    pub fn shown(&self, place: Rect, area: Rect) -> Rect {
        let [x, y, w, h] = self.offset.map(|spring| spring.value());
        let rect = Rect::new(
            place.x + x,
            place.y + y,
            (place.w + w).max(0.0),
            (place.h + h).max(0.0),
        );
        rect.lerp(area, self.zoom.value())
    }

    fn step(&mut self, step: Step, params: SpringParams) -> bool {
        let mut moving = false;
        for spring in &mut self.offset {
            moving |= step.apply(spring, params, POINT_PRECISION);
        }
        moving |= step.apply(&mut self.opacity, params, UNIT_PRECISION * 10.0);
        moving |= step.apply(&mut self.zoom, params, UNIT_PRECISION);
        moving |= step.apply(&mut self.focus, params, UNIT_PRECISION * 10.0);
        moving
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Node {
    Leaf(Pane),
    Split(Split),
}

#[derive(Clone, Debug)]
pub(crate) struct Split {
    pub axis: Axis,
    pub children: Vec<Child>,
}

#[derive(Clone, Debug)]
pub(crate) struct Child {
    /// Stable while the child lives, so a divider drag can find it again after the tree changes.
    pub id: u64,
    pub node: Node,
    pub weight: Spring,
    pub presence: Spring,
    /// Leaving: its presence is heading for 0, and it's dropped once it gets there.
    pub exiting: bool,
}

/// Which layout to compute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Where things are now.
    Live,
    /// Where things will be once every spring has settled.
    Settled,
}

/// A pane's place in the layout.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tile {
    pub pane: Pane,
    pub rect: Rect,
    /// The pane, or a split it's in, is leaving.
    pub exiting: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Divider {
    pub id: DividerId,
    pub axis: Axis,
    /// The line between the two children: zero thick, unless a leaving child is between them.
    pub rect: Rect,
}

/// Hands out the ids of a workspace.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ids {
    last: u64,
}

impl Ids {
    pub fn next(&mut self) -> u64 {
        self.last += 1;
        self.last
    }
}

impl Child {
    /// Starts it leaving, with every pane in it.
    fn leave(&mut self) {
        self.exiting = true;
        self.presence.set_target(0.0);
        self.node
            .each_pane_mut(&mut |pane| pane.opacity.set_target(0.0));
    }

    fn share(&self, mode: Mode) -> f32 {
        match mode {
            Mode::Live => self.weight.value().max(0.0) * self.presence.value().max(0.0),
            Mode::Settled if self.exiting => 0.0,
            Mode::Settled => self.weight.target().max(0.0),
        }
    }

    /// The live share is the product of two nonnegative spring values.
    fn share_velocity(&self) -> f32 {
        let (weight, presence) = (self.weight.value(), self.presence.value());
        if weight <= 0.0 || presence <= 0.0 {
            return 0.0;
        }
        self.weight.velocity() * presence + weight * self.presence.velocity()
    }

    fn is_at_rest(&self) -> bool {
        !self.exiting && self.weight.is_settled() && self.presence.is_settled()
    }
}

impl Split {
    /// Shares, their sum and whether the shares are fixed until a child has size.
    fn shares(&self, mode: Mode) -> (Vec<f32>, f32, bool) {
        let mut shares: Vec<f32> = self
            .children
            .iter()
            .map(|child| child.share(mode))
            .collect();
        let mut total: f32 = shares.iter().sum();
        let fixed = total <= 1e-6;
        if fixed {
            // Nothing has a size yet. Give the room to the children that are staying.
            let any_staying = self.children.iter().any(|child| !child.exiting);
            for (share, child) in shares.iter_mut().zip(&self.children) {
                *share = if !child.exiting || !any_staying {
                    1.0
                } else {
                    0.0
                };
            }
            total = shares.iter().sum();
        }
        (shares, total, fixed)
    }

    /// Each child's rectangle inside `rect`.
    fn child_rects(&self, rect: Rect, mode: Mode) -> Vec<Rect> {
        let (shares, total, _) = self.shares(mode);
        let (start, len) = rect.span(self.axis);
        let mut at = start;
        shares
            .iter()
            .map(|share| {
                let child_len = len * share / total;
                let child_rect = rect.with_span(self.axis, at, child_len);
                at += child_len;
                child_rect
            })
            .collect()
    }

    fn has_staying_child(&self) -> bool {
        self.children.iter().any(|child| !child.exiting)
    }

    /// The staying child after `index`, and the one before it.
    fn staying_neighbors(&self, index: usize) -> (Option<usize>, Option<usize>) {
        let after = (index + 1..self.children.len()).find(|&j| !self.children[j].exiting);
        let before = (0..index).rev().find(|&j| !self.children[j].exiting);
        (after, before)
    }
}

impl Default for Node {
    fn default() -> Self {
        Node::Split(Split {
            axis: Axis::Horizontal,
            children: Vec::new(),
        })
    }
}

impl Node {
    // Reading the layout

    /// Every pane's place inside `area`, in layout order.
    pub fn tiles(&self, area: Rect, mode: Mode) -> Vec<Tile> {
        let mut tiles = Vec::new();
        self.walk(area, mode, false, &mut tiles, None);
        tiles
    }

    /// The dividers between panes that are staying, where they are now.
    pub fn dividers(&self, area: Rect) -> Vec<Divider> {
        let mut dividers = Vec::new();
        self.walk(
            area,
            Mode::Live,
            false,
            &mut Vec::new(),
            Some(&mut dividers),
        );
        dividers
    }

    fn walk(
        &self,
        rect: Rect,
        mode: Mode,
        exiting: bool,
        tiles: &mut Vec<Tile>,
        mut dividers: Option<&mut Vec<Divider>>,
    ) {
        match self {
            Node::Leaf(pane) => tiles.push(Tile {
                pane: *pane,
                rect,
                exiting,
            }),
            Node::Split(split) => {
                let rects = split.child_rects(rect, mode);
                if !exiting && let Some(dividers) = dividers.as_deref_mut() {
                    let staying: Vec<usize> = (0..split.children.len())
                        .filter(|&i| !split.children[i].exiting)
                        .collect();
                    for pair in staying.windows(2) {
                        let (start, len) = rects[pair[0]].span(split.axis);
                        let end = rects[pair[1]].span(split.axis).0;
                        dividers.push(Divider {
                            id: DividerId(split.children[pair[0]].id),
                            axis: split.axis,
                            rect: rect.with_span(split.axis, start + len, end - start - len),
                        });
                    }
                }
                for (child, child_rect) in split.children.iter().zip(rects) {
                    child.node.walk(
                        child_rect,
                        mode,
                        exiting || child.exiting,
                        tiles,
                        dividers.as_deref_mut(),
                    );
                }
            }
        }
    }

    /// The child indexes leading to a pane, from the root.
    pub fn path_to(&self, id: PaneId) -> Option<Vec<usize>> {
        fn find(node: &Node, id: PaneId, path: &mut Vec<usize>) -> bool {
            match node {
                Node::Leaf(pane) => pane.id == id,
                Node::Split(split) => split.children.iter().enumerate().any(|(index, child)| {
                    path.push(index);
                    let found = find(&child.node, id, path);
                    if !found {
                        path.pop();
                    }
                    found
                }),
            }
        }
        let mut path = Vec::new();
        find(self, id, &mut path).then_some(path)
    }

    fn node_mut(&mut self, path: &[usize]) -> &mut Node {
        let mut node = self;
        for &index in path {
            node = &mut node.split_mut().children[index].node;
        }
        node
    }

    fn split_mut(&mut self) -> &mut Split {
        match self {
            Node::Split(split) => split,
            Node::Leaf(_) => unreachable!("a path only goes through splits"),
        }
    }

    pub fn pane_mut(&mut self, id: PaneId) -> Option<&mut Pane> {
        let path = self.path_to(id)?;
        match self.node_mut(&path) {
            Node::Leaf(pane) => Some(pane),
            Node::Split(_) => None,
        }
    }

    pub fn each_pane_mut(&mut self, f: &mut impl FnMut(&mut Pane)) {
        match self {
            Node::Leaf(pane) => f(pane),
            Node::Split(split) => split
                .children
                .iter_mut()
                .for_each(|child| child.node.each_pane_mut(f)),
        }
    }

    // Changing the layout

    /// A closing row can hide a column group which will merge into its parent.
    /// Until it does, the live tree and the settled tree can disagree on neighbors.
    pub fn has_temporary_group(&self, parent: Option<Axis>) -> bool {
        let Node::Split(split) = self else {
            return false;
        };
        let staying = || split.children.iter().filter(|child| !child.exiting);
        Some(split.axis) == parent
            || staying().count() == 1
            || staying().any(|child| child.node.has_temporary_group(Some(split.axis)))
    }

    /// Fit the live groups to the destination sizes without disturbing their
    /// current positions or velocities. Normalization preserves leaf order.
    pub fn retarget(&mut self, tiles: &mut impl Iterator<Item = Tile>) -> Rect {
        let split = match self {
            Self::Leaf(pane) => {
                let tile = tiles.next().expect("one destination per staying pane");
                debug_assert_eq!(tile.pane.id, pane.id);
                return tile.rect;
            }
            Self::Split(split) => split,
        };
        // Columns add their widths and share a height. Rows do the reverse.
        let mut rect = Rect::default();
        let mut total = 0.0;
        let mut length = 0.0;
        let mut sizes = Vec::new();
        for child in split.children.iter_mut().filter(|child| !child.exiting) {
            rect = child.node.retarget(tiles);
            let size = rect.span(split.axis).1;
            total += child.weight.target();
            length += size;
            sizes.push((child, size));
        }
        if length > 0.0 {
            for (child, size) in sizes {
                let target = total * size / length;
                if (child.weight.target() - target).abs() > 1e-6 * total {
                    child.weight.set_target(target);
                }
            }
        }
        rect.with_span(split.axis, 0.0, length)
    }

    /// Divides `anchor`'s place between it and `new`, which enters on the `direction` side.
    pub fn split(
        &mut self,
        anchor: PaneId,
        direction: Direction,
        new: Pane,
        ids: &mut Ids,
    ) -> bool {
        self.insert_beside(anchor, direction, new, 0.5, Spring::from_to(0.0, 1.0), ids)
    }

    /// Divide the anchor's place without moving the other panes.
    fn insert_beside(
        &mut self,
        anchor: PaneId,
        direction: Direction,
        new: Pane,
        share: f32,
        presence: Spring,
        ids: &mut Ids,
    ) -> bool {
        let Some(path) = self.path_to(anchor) else {
            return false;
        };
        if !presence.is_settled()
            && let Some((&index, path)) = path.split_last()
            && let Node::Split(parent) = self.node_mut(path)
            && parent.axis == direction.axis()
        {
            // Treat the two panes as siblings immediately. Otherwise closing one
            // redistributes its space differently before and after normalization.
            let anchor = &mut parent.children[index];
            // As the new pane opens, the anchor gives it exactly that much
            // weight. Copying the anchor's presence into the new weight keeps
            // their combined share intact even if the anchor is still entering.
            let transfer = anchor.weight.target() * share;
            anchor.weight.set_target(anchor.weight.target() - transfer);
            let mut child = Child {
                id: ids.next(),
                node: Node::Leaf(new),
                weight: anchor.presence.scaled(transfer),
                presence,
                exiting: false,
            };
            // The original divider still follows the last of the two panes.
            if direction.is_forward() {
                std::mem::swap(&mut anchor.id, &mut child.id);
            }
            parent
                .children
                .insert(index + usize::from(direction.is_forward()), child);
            return true;
        }
        self.node_mut(&path)
            .wrap(direction, new, share, presence, ids);
        true
    }

    /// Replaces this node with a split of itself and `new`, which gets `share` of it.
    fn wrap(
        &mut self,
        direction: Direction,
        new: Pane,
        share: f32,
        presence: Spring,
        ids: &mut Ids,
    ) {
        let old = Child {
            id: ids.next(),
            node: std::mem::take(self),
            weight: Spring::at(1.0 - share),
            presence: Spring::at(1.0),
            exiting: false,
        };
        let new = Child {
            id: ids.next(),
            node: Node::Leaf(new),
            weight: Spring::at(share),
            presence,
            exiting: false,
        };
        let children = if direction.is_forward() {
            vec![old, new]
        } else {
            vec![new, old]
        };
        *self = Node::Split(Split {
            axis: direction.axis(),
            children,
        });
    }

    /// Starts the pane leaving. Returns false if nothing would be left: the tree is untouched
    /// then, and it's the tab that closes.
    pub fn close(&mut self, id: PaneId) -> bool {
        let Some(path) = self.path_to(id) else {
            return true;
        };
        self.retire(path)
    }

    /// Starts the child at `path` leaving. If it's the last one staying in its split, the split
    /// leaves instead, and so on upwards. Returns false if that reaches the root.
    fn retire(&mut self, mut path: Vec<usize>) -> bool {
        loop {
            let Some(index) = path.pop() else {
                return false;
            };
            let split = self.node_mut(&path).split_mut();
            let others_stay = split
                .children
                .iter()
                .enumerate()
                .any(|(i, child)| i != index && !child.exiting);
            if others_stay {
                split.children[index].leave();
                return true;
            }
        }
    }

    /// Velocity of the layout slot (x, y, width, height), before the pane's own
    /// offset and zoom. Only swaps need it, so follow just the two affected paths.
    fn slot_velocity(&self, path: &[usize], mut area: Rect) -> [f32; 4] {
        let mut node = self;
        let mut velocity = Rect::default();
        for &index in path {
            let Node::Split(split) = node else {
                unreachable!("a path only goes through splits")
            };
            let axis = split.axis;
            let (shares, total, fixed) = split.shares(Mode::Live);
            let rate = |c: &Child| if fixed { 0.0 } else { c.share_velocity() };
            let total_rate: f32 = split.children.iter().map(rate).sum();
            let length = area.span(axis).1;
            let (start_rate, length_rate) = velocity.span(axis);
            // Each length = share × scale, with scale = parent length / total.
            let scale = length / total;
            let scale_rate = (length_rate - scale * total_rate) / total;
            let child_rate = |i: usize| shares[i] * scale_rate + rate(&split.children[i]) * scale;
            let before: f32 = (0..index).map(child_rate).sum();
            velocity = velocity.with_span(axis, start_rate + before, child_rate(index));
            area = area.with_span(axis, 0.0, length * shares[index] / total);
            node = &split.children[index].node;
        }
        velocity.components()
    }

    /// Exchanges two panes' places.
    pub fn swap(&mut self, a: PaneId, b: PaneId, area: Rect) -> bool {
        let (Some(path_a), Some(path_b)) = (self.path_to(a), self.path_to(b)) else {
            return false;
        };
        let Node::Leaf(mut pane_a) = *self.node_mut(&path_a) else {
            return false;
        };
        let Node::Leaf(mut pane_b) = *self.node_mut(&path_b) else {
            return false;
        };
        // The offsets travel with the panes. Rebase their velocities on the new
        // slots so both edges of each pane keep moving at the same speed.
        let va = self.slot_velocity(&path_a, area);
        let vb = self.slot_velocity(&path_b, area);
        for i in 0..4 {
            let delta = va[i] - vb[i];
            let (a, b) = (&mut pane_a.offset[i], &mut pane_b.offset[i]);
            a.set_velocity(a.velocity() + delta);
            b.set_velocity(b.velocity() - delta);
        }
        *self.node_mut(&path_a) = Node::Leaf(pane_b);
        *self.node_mut(&path_b) = Node::Leaf(pane_a);
        true
    }

    /// Takes the pane out of its place and puts it on the `direction` side of `anchor`, or of
    /// the whole tab when there's no anchor. It moves at once: the tab makes that a glide.
    pub fn move_pane(
        &mut self,
        id: PaneId,
        direction: Direction,
        anchor: Option<PaneId>,
        ids: &mut Ids,
    ) -> bool {
        if anchor == Some(id) || anchor.is_some_and(|anchor| self.path_to(anchor).is_none()) {
            return false;
        }
        let Some(mut path) = self.path_to(id) else {
            return false;
        };
        // The only pane has nowhere to move.
        let Some(index) = path.pop() else {
            return false;
        };
        let parent = self.node_mut(&path).split_mut();
        let Node::Leaf(pane) = parent.children.remove(index).node else {
            return false;
        };
        // If only leaving panes are left where it was, they leave together.
        let mut rest_is_leaving = false;
        if !parent.has_staying_child() {
            rest_is_leaving = !self.retire(path);
        }
        match anchor {
            Some(anchor) => {
                self.insert_beside(anchor, direction, pane, 0.5, Spring::at(1.0), ids);
            }
            None => {
                // Beside columns (or rows) it becomes one more of them, the same size.
                let share = match &*self {
                    Node::Split(split) if split.axis == direction.axis() => {
                        let staying = split.children.iter().filter(|child| !child.exiting).count();
                        1.0 / (staying.max(1) as f32 + 1.0)
                    }
                    _ => 0.5,
                };
                self.wrap(direction, pane, share, Spring::at(1.0), ids);
                if rest_is_leaving {
                    let rest = self
                        .split_mut()
                        .children
                        .iter_mut()
                        .find(|child| matches!(child.node, Node::Split(_)));
                    if let Some(rest) = rest {
                        rest.leave();
                    }
                }
            }
        }
        self.normalize();
        true
    }

    /// Moves the nearest divider along `direction`'s axis by `amount` points that way, by giving
    /// the weights on both sides new targets. The divider after the pane comes first, then the
    /// one before it. Sizes are the settled ones, so repeated calls add up while it's moving.
    pub fn resize(
        &mut self,
        id: PaneId,
        direction: Direction,
        amount: f32,
        area: Rect,
        min: f32,
    ) -> bool {
        let Some(path) = self.path_to(id) else {
            return false;
        };
        // The splits on the way down, each with its settled rectangle.
        let mut rects = Vec::with_capacity(path.len());
        let mut node = &*self;
        let mut rect = area;
        for &index in &path {
            let Node::Split(split) = node else {
                unreachable!("a path only goes through splits")
            };
            rects.push(rect);
            rect = split.child_rects(rect, Mode::Settled)[index];
            node = &split.children[index].node;
        }
        let axis = direction.axis();
        for depth in (0..path.len()).rev() {
            let split = self.node_mut(&path[..depth]).split_mut();
            if split.axis != axis {
                continue;
            }
            let (i, j) = match split.staying_neighbors(path[depth]) {
                (Some(after), _) => (path[depth], after),
                (None, Some(before)) => (before, path[depth]),
                (None, None) => continue,
            };
            let child_rects = split.child_rects(rects[depth], Mode::Settled);
            let len_i = child_rects[i].span(axis).1;
            let pair = len_i + child_rects[j].span(axis).1;
            if pair <= 0.0 {
                return false;
            }
            let min = min.min(pair / 2.0);
            let delta = if direction.is_forward() {
                amount
            } else {
                -amount
            };
            let fraction = (len_i + delta).clamp(min, pair - min) / pair;
            let weights = split.children[i].weight.target() + split.children[j].weight.target();
            split.children[i].weight.set_target(weights * fraction);
            split.children[j]
                .weight
                .set_target(weights * (1.0 - fraction));
            return true;
        }
        false
    }

    /// Follows a pointer with a divider. `position` is where the divider should be along its
    /// split's axis; `None` only takes hold of it, stopping the two weights where they are.
    pub fn drag(
        &mut self,
        divider: DividerId,
        position: Option<f32>,
        area: Rect,
        min: f32,
    ) -> bool {
        let Node::Split(split) = self else {
            return false;
        };
        let rects = split.child_rects(area, Mode::Live);
        let grabbed = split
            .children
            .iter()
            .position(|child| child.id == divider.0 && !child.exiting);
        if let Some(i) = grabbed {
            let (Some(j), _) = split.staying_neighbors(i) else {
                return false;
            };
            match position {
                None => {
                    split.children[i].weight.halt();
                    split.children[j].weight.halt();
                }
                Some(position) => {
                    let (start, len_i) = rects[i].span(split.axis);
                    let pair = len_i + rects[j].span(split.axis).1;
                    if pair > 0.0 {
                        let min = min.min(pair / 2.0);
                        let fraction = (position - start).clamp(min, pair - min) / pair;
                        let weights =
                            split.children[i].weight.value() + split.children[j].weight.value();
                        split.children[i].weight.jump(weights * fraction);
                        split.children[j].weight.jump(weights * (1.0 - fraction));
                    }
                }
            }
            return true;
        }
        split
            .children
            .iter_mut()
            .zip(rects)
            .any(|(child, rect)| child.node.drag(divider, position, rect, min))
    }

    // Time

    /// Advances every spring. Returns whether anything is still moving.
    pub fn step(&mut self, step: Step, params: SpringParams) -> bool {
        match self {
            Node::Leaf(pane) => pane.step(step, params),
            Node::Split(split) => {
                let mut moving = false;
                for child in &mut split.children {
                    moving |= step.apply(&mut child.weight, params, UNIT_PRECISION);
                    moving |= step.apply(&mut child.presence, params, UNIT_PRECISION);
                    moving |= child.node.step(step, params);
                }
                moving
            }
        }
    }

    /// Tidies the tree's shape without moving anything on screen.
    pub fn normalize(&mut self) {
        let Node::Split(split) = self else { return };
        // Children that have finished leaving take no room any more.
        split
            .children
            .retain(|child| !(child.exiting && child.presence.is_settled()));
        for child in &mut split.children {
            child.node.normalize();
        }
        // A nested split of the same axis, with its children at rest, divides its own room in
        // fixed proportions. Its children can take those shares of the parent directly, with the
        // nested split's own weight and presence (which may still be moving).
        let mut index = 0;
        while index < split.children.len() {
            let mergeable = matches!(
                &split.children[index].node,
                Node::Split(inner)
                    if inner.axis == split.axis && inner.children.len() > 1 && inner.children.iter().all(Child::is_at_rest)
            );
            if !mergeable {
                index += 1;
                continue;
            }
            let outer = split.children.remove(index);
            let Node::Split(inner) = outer.node else {
                unreachable!()
            };
            let total: f32 = inner
                .children
                .iter()
                .map(|child| child.weight.value())
                .sum();
            let count = inner.children.len();
            for (offset, mut child) in inner.children.into_iter().enumerate() {
                child.weight = outer.weight.scaled(child.weight.value() / total);
                child.presence = outer.presence;
                child.exiting = outer.exiting;
                // The divider after the nested split is now the one after its last child.
                if offset == count - 1 {
                    child.id = outer.id;
                }
                split.children.insert(index + offset, child);
            }
            index += count;
        }
        // An only child fills its split whatever its weight, so it can stand in for it. (If it's
        // leaving, the split is too: `retire` saw to that, so it's dropped from above.)
        if split.children.len() == 1 && !split.children[0].exiting {
            *self = split.children.remove(0).node;
        }
    }
}

#[cfg(test)]
impl Node {
    /// Panics unless the tree is in the shape `normalize` leaves once everything is at rest.
    pub fn assert_tidy(&self, parent_axis: Option<Axis>) {
        if let Node::Split(split) = self {
            assert!(
                split.children.len() > 1,
                "a split with {} children",
                split.children.len()
            );
            assert_ne!(
                Some(split.axis),
                parent_axis,
                "a split nested in one of its own axis"
            );
            for child in &split.children {
                assert!(child.is_at_rest(), "{child:?}");
                child.node.assert_tidy(Some(split.axis));
            }
        }
    }
}
