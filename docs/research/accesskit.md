[Engine notes](../README.md) / [Research](README.md)

# AccessKit

AccessKit is a Rust library that lets a UI framework describe its controls to the operating system. If we draw a tab in Metal, VoiceOver still needs to know its name, whether it’s selected and what to do when someone activates it. [[1]](#ref-1) [[2]](#ref-2)

**On this page**

- [The accessibility tree](#the-accessibility-tree)
- [Overlapping tabs](#overlapping-tabs)
- [Updating or closing a tab](#updating-or-closing-a-tab)
- [Screen reader notifications](#screen-reader-notifications)
- [Pros and cons](#pros-and-cons)
- [References](#references)

## The accessibility tree

An accessibility tree is a description of the controls in a window. Each control has an ID, a role, a position and a set of actions. For a window with two tabs, a simplified tree might look like this. [[1]](#ref-1) [[3]](#ref-3)

```text
Window
  Tab group
    Alpha    selected, can be pressed
    Beta     can be pressed
  Editor     has keyboard focus
```

Alpha can be selected while the editor has keyboard focus. On macOS, AccessKit describes each tab as a radio button with a tab-specific role. A request to press it goes back to the app. We can handle that with the same command we use for a mouse click. [[3]](#ref-3) [[4]](#ref-4) [[5]](#ref-5)

AppKit also lets us create an `NSAccessibilityElement` for a control that has no view of its own. We could give each tab and divider an object while drawing the entire interface inside one `NSView`. A decorative focus ring wouldn’t need a separate object. [[2]](#ref-2)

## Overlapping tabs

I used AccessKit’s Rust code to create two tabs. Alpha covered x = 0 to 100. Beta covered x = 60 to 160. Both were 30 units tall. The point (75, 10) was inside both tabs. [[6]](#ref-6)

| Order in the parent | Tab at (75, 10) | Keyboard focus in this test |
| --- | --- | --- |
| Alpha, Beta | Beta | Alpha |
| Beta, Alpha | Alpha | Alpha |

AccessKit checks the last child first. Reversing the order changed which tab it found, even though the rectangles hadn’t moved. When I moved the parent down 40 units, both tabs moved with it. I didn’t have to update either child. [[6]](#ref-6)

While you drag a tab across its neighbor, we draw the dragged tab in front. I’d use that same order to answer a question about the point under the pointer, while keeping the reading order stable for keyboard navigation.

## Updating or closing a tab

An AccessKit update can omit unchanged controls. Each control it includes replaces the entire previous record. When I sent just Alpha’s new rectangle, the label, selection and click action all disappeared. [[7]](#ref-7)

I also removed Alpha while leaving keyboard focus on it. AccessKit rejected the invalid tree with a panic in both debug and release builds. Moving focus to Beta in the same update worked. A Windows application reported a similar missing-focus issue in another version. [[7]](#ref-7) [[8]](#ref-8)

<details>
<summary>Rust test and setup</summary>

I ran all 217 consumer tests and the example below using AccessKit at `82f3f8e`. Put the checkout in `src` and the example in `probe/src/main.rs`, with the manifest in `probe/Cargo.toml`. From `probe`, run `cargo run` and `cargo run --release`. The missing-focus case intentionally triggers a panic inside the test. The delayed action is simulated.

```toml
[package]
name = "kit-probe"
version = "0.0.0"
edition = "2024"
[dependencies]
accesskit = {path = "../src/accesskit"}
accesskit_consumer = {path = "../src/accesskit_consumer"}
```

```rust
use accesskit::{
    Action, ActionRequest, Node, NodeId, Point, Rect, Role, TreeId, TreeInfo, TreeUpdate,
};
use accesskit_consumer::{NodeRef, Tree, TreeChangeHandler, common_filter};
const ROOT: NodeId = NodeId(0);
const A: NodeId = NodeId(1);
const B: NodeId = NodeId(2);
const C: NodeId = NodeId(3);
struct Log;
impl TreeChangeHandler for Log {
    fn node_added(&mut self, _: &NodeRef) {}
    fn node_updated(&mut self, _: &NodeRef, _: &NodeRef) {}
    fn focus_moved(&mut self, old: Option<&NodeRef>, new: Option<&NodeRef>) {
        println!(
            "Focus {:?} -> {:?}",
            old.and_then(|n| n.label()),
            new.and_then(|n| n.label())
        );
    }
    fn node_removed(&mut self, n: &NodeRef) {
        println!("Removed {:?}", n.label());
    }
}
fn parent(children: &[NodeId]) -> Node {
    let mut n = Node::new(Role::TabList);
    n.set_children(children.to_vec());
    n
}
fn geo(x: f64) -> Node {
    let mut n = Node::new(Role::Tab);
    n.set_bounds(Rect {
        x0: x,
        y0: 0.,
        x1: x + 100.,
        y1: 30.,
    });
    n
}
fn tab(name: &str, x: f64, selected: bool) -> Node {
    let mut n = geo(x);
    n.set_label(name);
    n.set_selected(selected);
    n.add_action(Action::Focus);
    n.add_action(Action::Click);
    n
}
fn delta(focus: NodeId, nodes: Vec<(NodeId, Node)>) -> TreeUpdate {
    TreeUpdate {
        nodes,
        tree: None,
        tree_id: TreeId::ROOT,
        focus,
    }
}
fn initial() -> Tree {
    let mut u = delta(
        A,
        vec![
            (ROOT, parent(&[A, B])),
            (A, tab("Alpha", 0., true)),
            (B, tab("Beta", 60., false)),
        ],
    );
    u.tree = Some(TreeInfo::new(ROOT));
    Tree::new(u, true)
}
fn hit(t: &Tree) -> String {
    t.state()
        .root()
        .node_at_point(Point { x: 75., y: 10. }, &common_filter)
        .unwrap()
        .label()
        .unwrap()
}
fn resolve(t: &Tree, req: &ActionRequest) -> Option<String> {
    let n = t
        .state()
        .node_by_tree_local_id(req.target_node, req.target_tree)?;
    n.data()
        .supports_action(req.action)
        .then(|| n.label())
        .flatten()
}
fn main() {
    let bar = NodeId(42);
    let mut win = Node::new(Role::Window);
    win.set_children(vec![bar]);
    let mut u = delta(
        A,
        vec![
            (ROOT, win),
            (bar, parent(&[A, B])),
            (A, tab("Alpha", 0., true)),
            (B, tab("Beta", 60., false)),
        ],
    );
    u.tree = Some(TreeInfo::new(ROOT));
    let mut g = Tree::new(u, true);
    assert_eq!(hit(&g), "Beta");
    let mut list = parent(&[A, B]);
    list.set_transform(accesskit::Affine::translate((0., 40.)));
    g.update_and_process_changes(delta(A, vec![(bar, list)]), &mut Log);
    assert_eq!(g.state().focus().unwrap().bounding_box().unwrap().y0, 40.);
    assert!(
        g.state()
            .root()
            .node_at_point(Point { x: 75., y: 10. }, &common_filter)
            .is_none()
    );
    let moved = g
        .state()
        .root()
        .node_at_point(Point { x: 75., y: 50. }, &common_filter)
        .unwrap()
        .label();
    assert_eq!(moved.as_deref(), Some("Beta"));
    println!(
        "Only the parent shifted y by +40. Alpha's top is now 40, (75,10) misses, (75,50) hits {moved:?}."
    );
    let mut t = initial();
    let saved = ActionRequest {
        action: Action::Click,
        target_tree: TreeId::ROOT,
        target_node: A,
        data: None,
    };
    assert_eq!(hit(&t), "Beta");
    print!("At (75,10), [A,B] hit {}; ", hit(&t));
    t.update_and_process_changes(delta(A, vec![(ROOT, parent(&[B, A]))]), &mut Log);
    assert_eq!(hit(&t), "Alpha");
    assert_eq!(t.state().focus().unwrap().label().as_deref(), Some("Alpha"));
    println!(
        "[B,A] hit {} at identical bounds, focus stays Alpha",
        hit(&t)
    );
    t.update_host_focus_state_and_process_changes(false, &mut Log);
    assert!(t.state().focus().is_none());
    assert_eq!(t.state().focus_in_tree().label().as_deref(), Some("Alpha"));
    t.update_host_focus_state_and_process_changes(true, &mut Log);
    assert_eq!(resolve(&t, &saved).as_deref(), Some("Alpha"));
    t.update_and_process_changes(delta(A, vec![(A, geo(20.))]), &mut Log);
    let n = t.state().focus().unwrap();
    let out = (
        n.label(),
        n.is_selected(),
        n.data().supports_action(Action::Click),
    );
    println!("Bounds-only node, label/selection/click = {:?}", out);
    assert_eq!(out, (None, None, false));
    let mut t = initial();
    t.update_and_process_changes(
        delta(B, vec![(ROOT, parent(&[B])), (B, tab("Beta", 60., true))]),
        &mut Log,
    );
    assert!(resolve(&t, &saved).is_none());
    t.update_and_process_changes(
        delta(
            B,
            vec![(ROOT, parent(&[B, C])), (C, tab("Alpha", 0., false))],
        ),
        &mut Log,
    );
    assert!(resolve(&t, &saved).is_none());
    println!(
        "Old request lookup after undo with fresh ID = {:?}",
        resolve(&t, &saved)
    );
    t.update_and_process_changes(
        delta(
            B,
            vec![(ROOT, parent(&[B, C, A])), (A, tab("Gamma", 160., false))],
        ),
        &mut Log,
    );
    println!(
        "Old request lookup after recycling A = {:?}",
        resolve(&t, &saved)
    );
    assert_eq!(resolve(&t, &saved).as_deref(), Some("Gamma"));
    let invalid_close = std::panic::catch_unwind(|| {
        let mut t = initial();
        t.update_and_process_changes(delta(A, vec![(ROOT, parent(&[B]))]), &mut Log);
    });
    assert!(invalid_close.is_err());
    println!("Invalid close with missing focus was rejected. Checks passed.");
}
```

</details>

For our app, I’d stop accepting actions on a closing tab and transfer focus in the same update. The renderer can finish fading the tab out. If the tab has already been removed, reusing its ID for a new document could send an old request to the wrong tab. [[7]](#ref-7) [[5]](#ref-5)

## Screen reader notifications

AppKit can call back into the app while it delivers a notification. AccessKit updates the tree before sending those notifications. It also sends certain selection changes for other controls before the focused control’s change, because the order affects what VoiceOver announces. [[9]](#ref-9)

A Slint bug illustrates what can go wrong in a long list. The list had 60 items but only 18 live controls. By item 20, focus went back to the list itself. The code had used the row number in the full list to index the visible controls. Slint changed it to look up the logical item instead. [[10]](#ref-10)

## Pros and cons

- We can test labels, focus and positions without opening a window. Moving an entire tab strip can take a single update to the parent.
- We still have to keep the accessibility tree in sync with the app and follow each operating system’s conventions for text ranges, actions and notifications.

These tests exercised the Rust library. I haven’t run a live VoiceOver session. The interaction I’d check on a Mac is closing the focused tab during a reorder, undoing the close and resizing a split with the keyboard.

## References

<a name="ref-1"></a>**[1] AccessKit authors.** [Project overview](https://accesskit.dev/) · [Architecture](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/ARCHITECTURE.md#L12-L50). Revision 82f3f8e throughout.

<a name="ref-2"></a>**[2] Apple.** [Implementing Accessibility for Custom Controls](https://developer.apple.com/library/archive/documentation/Accessibility/Conceptual/AccessibilityMacOSX/ImplementingAccessibilityforCustomControls.html). Accessibility Programming Guide for OS X.

<a name="ref-3"></a>**[3] AccessKit authors.** [macOS roles](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/adapters/macos/src/node.rs#L158-L167) · [Tab button subrole](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/adapters/macos/src/node.rs#L285-L287) · [Selection value](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/adapters/macos/src/node.rs#L344-L352) · [Tabs in a group](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/adapters/macos/src/node.rs#L1183-L1196)

<a name="ref-4"></a>**[4] AccessKit authors.** [Window focus](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/accesskit_consumer/src/tree.rs#L525-L546) · [Focus tests](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/accesskit_consumer/src/tree.rs#L3091-L3179)

<a name="ref-5"></a>**[5] AccessKit authors.** [Native objects](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/adapters/macos/src/context.rs#L70-L88) · [Press and resize actions](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/adapters/macos/src/node.rs#L698-L753) · [Looking up a live control](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/adapters/macos/src/node.rs#L1345-L1354)

<a name="ref-6"></a>**[6] AccessKit authors.** [Finding a node by position](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/accesskit_consumer/src/node.rs#L290-L395) · [macOS hit testing](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/adapters/macos/src/adapter.rs#L275-L294) · [Screen coordinates and UTF-16](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/adapters/macos/src/util.rs#L13-L81)

<a name="ref-7"></a>**[7] AccessKit authors.** [TreeUpdate](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/accesskit/src/lib.rs#L3197-L3260) · [Validating focus](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/accesskit_consumer/src/tree.rs#L85-L96) · [Node IDs](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/accesskit/src/lib.rs#L703-L715) · [Action requests](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/accesskit/src/lib.rs#L3327-L3337)

<a name="ref-8"></a>**[8] WordCraft contributors.** [Missing focus on Windows, issue 2726](https://github.com/storytold/wordcraft/issues/2726). Separate application and version.

<a name="ref-9"></a>**[9] AccessKit authors.** [Callbacks while delivering notifications](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/adapters/macos/src/event.rs#L108-L131) · [VoiceOver event order](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/adapters/macos/src/event.rs#L264-L334) · [Inactive adapter](https://github.com/AccessKit/accesskit/blob/82f3f8ea114561f640ca0119d4381fcf197945f4/adapters/macos/src/adapter.rs#L106-L144)

<a name="ref-10"></a>**[10] John-Howard and Slint contributors.** [Corrected diagnosis, issue 12644](https://github.com/slint-ui/slint/issues/12644) · [Focus in a virtual list, issue 12645](https://github.com/slint-ui/slint/issues/12645) · [Fix, pull request 13425](https://github.com/slint-ui/slint/pull/13425). July–October 2026.
