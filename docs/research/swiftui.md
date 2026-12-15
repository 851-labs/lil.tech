[Engine notes](../README.md) / [Research](README.md)

# SwiftUI

SwiftUI is Apple’s declarative UI framework. You describe what a view looks like for a given state. When that state changes, SwiftUI figures out which views need an update and which properties should animate. [[1]](#ref-1) [[2]](#ref-2)

**On this page**

- [How SwiftUI tracks changes](#how-swiftui-tracks-changes)
- [How withAnimation works](#how-withanimation-works)
- [Reversing a spring](#reversing-a-spring)
- [Comparing SwiftUI and our Rust spring](#comparing-swiftui-and-our-rust-spring)
- [Hit testing during a transition](#hit-testing-during-a-transition)
- [Pros and cons](#pros-and-cons)
- [References](#references)

## How SwiftUI tracks changes

Say a tab shows a document’s title and a dot when it has unsaved changes. To draw the tab, SwiftUI needs the title and the unsaved flag. It doesn’t need to read the whole document. A stable ID lets the tab keep its state when you move it to another position. [[1]](#ref-1)

I tried this with Swift’s `withObservationTracking`. The label read two properties of pane A, `title` and `dirty`. Depending on the flag, it displayed `Ideas` or `Ideas •`. [[3]](#ref-3)

| Change | Did the observer run? |
| --- | --- |
| Edit the text in pane A | No |
| Rename pane B | No |
| Set the unsaved flag on A | Yes |
| Rename A before reading the label again | No |
| Read the label with tracking again, then rename A | Yes |

This version of the observation API calls you once, on the first change to a property you read. To get another notification, you read the label again with tracking enabled. The table shows when that callback ran. SwiftUI can also update a view for other reasons. [[3]](#ref-3) [[1]](#ref-1)

<details>
<summary>Swift example for property tracking</summary>

Save as `observation.swift` and run `xcrun swift observation.swift` on a Mac. I used Swift 6.4.2.

```swift
import Observation
@Observable final class Pane {
    var title = "Ideas"
    var text = ""
    var dirty = false
    var label: String { title + (dirty ? " •" : "") }
}
let tab = Pane()
let other = Pane()
func track(_ tab:Pane){
    let label = withObservationTracking {
        tab.label
    } onChange: { print("invalidated") }
    print("label",label)
}
track(tab)
print("type")
tab.text = "a"
print("other")
other.title = "Another"
print("dirty")
tab.dirty = true
print("rename")
tab.title = "Thoughts"
print("read again")
track(tab)
print("rename again")
tab.title = "Drafts"
```

</details>

## How withAnimation works

```swift
withAnimation(.spring(duration: 0.25, bounce: 0)) {
    open.toggle()
}
```

`open` changes immediately. SwiftUI attaches the spring to the current update, which it calls a **transaction**. If the sidebar’s width depends on `open`, SwiftUI can animate the width after the closure has returned. [[2]](#ref-2)

Another option is `.animation(.spring, value: selected)`. If `selected` changes, other properties that change in the same update can animate too. To limit the animation to the size of a label, you can put just the scale effect in the closure. [[2]](#ref-2)

```swift
label.animation(.spring) { content in
    content.scaleEffect(selected ? 1.05 : 1)
}
```

Apple can run parts of an animation inside the app on a background thread. The particular effect matters. SwiftUI can update a built-in scale effect without running your view’s body each frame. In Apple’s custom circular layout example, animating the angle runs both the view’s body and layout on each frame. Code that needs the main actor can also move work back to the main thread. [[4]](#ref-4) [[5]](#ref-5) [[2]](#ref-2)

## Reversing a spring

I used Apple’s public `Spring` API to move a sidebar from 0 to 240 points. After 100 ms I changed the target back to zero. I tried it once with the current velocity of 1,228 points per second and once with the velocity reset to zero. [[6]](#ref-6)

| Time | Keep the velocity | Reset it to zero |
| --- | --- | --- |
| 100 ms | 171.70 pt | 171.70 pt |
| 108.33 ms | 176.72 pt | 168.42 pt |
| 116.67 ms | 173.71 pt | 160.25 pt |
| 150 ms | 127.75 pt | 110.28 pt |

With the original velocity, the sidebar kept opening for a few milliseconds before it closed. SwiftUI’s persistent springs can preserve velocity when you change the target of the same property. A gesture can also pass its release velocity to a spring. [[7]](#ref-7) [[2]](#ref-2)

A spring with `bounce: 0` can still overshoot if it starts with enough speed. With a target of 24 points and an initial speed of 2,000 points per second, it reached 37.05 points after 50 ms. We’d need a separate minimum width for a pane. [[6]](#ref-6)

The duration is approximate too. When I let the sidebar open for the full 250 ms, it had reached 236.74 of 240 points. Apple lets you distinguish between an animation being logically complete and the system removing it. [[6]](#ref-6) [[8]](#ref-8)

<details>
<summary>Swift example for velocity, overshoot and duration</summary>

Save as `spring.swift` and run `xcrun swift spring.swift`. This tests Apple’s public spring calculation without drawing a view.

```swift
import SwiftUI
import Foundation
func rounded(_ d: Double) -> String {String(format:"%.6f", d)}
for b in [0.0,0.12,0.25,-0.2] {
 let s = Spring(duration: 0.25, bounce:b)
 let finish = s.settlingDuration(target:240.0,initialVelocity:0.0,epsilon:0.001)
 print("bounce",b,"d",s.duration,"m",s.mass,"k",s.stiffness,"c",s.damping,"ts",s.settlingDuration,finish)
 var x=0.0, v=0.0
 s.update(value:&x,velocity:&v,target:240.0,deltaTime:0.100)
 print("opening at 100ms",rounded(x),rounded(v),"@250",rounded(s.value(target:240.0,time:0.250)),rounded(s.velocity(target:240.0,time:0.250)))
 for t in [0,1.0/120,2.0/120,0.05,0.250] {
    var y=x,u=v
    s.update(value:&y,velocity:&u,target:0.0,deltaTime:t)
    var z=x,q=0.0
    s.update(value:&z,velocity:&q,target:0.0,deltaTime:t)
    print("\(rounded(t)) → \(rounded(y)) v=\(rounded(u))  reset \(rounded(z))")
 }
 var a=0.0, w=2000.0
 s.update(value:&a,velocity:&w,target:24.0,deltaTime:0.05)
 print("throw 2000 pts/s to 24pt sampled 50ms",rounded(a),rounded(w))
}
```

</details>

## Comparing SwiftUI and our Rust spring

Both APIs let us advance a spring by an amount of time. I tried advancing 100 ms in one call, six calls and twelve calls. Each call used the position and velocity from the previous one. The table shows the final position in points. [[6]](#ref-6) [[9]](#ref-9)

| Spring and bounce | 1 step | 6 steps | 12 steps |
| --- | --- | --- | --- |
| SwiftUI +0.12 | 185.05 | 185.05 | 185.05 |
| Rust +0.12 | 185.05 | 185.05 | 185.05 |
| SwiftUI −0.20 | 149.45 | 159.55 | 168.70 |
| Rust −0.20 | 149.45 | 149.45 | 149.45 |

With a negative bounce, which makes the spring more heavily damped, the single step and twelve steps differed by 19.25 points in Apple’s `Spring.update`. At 100 ms the function returned a speed of 1,358 pt/s. Estimating the speed from the change in position around that instant gave 1,118 pt/s.

That difference matters because the next call uses the returned speed. This result applies to the public calculation on the Mac I tested. It doesn’t establish how SwiftUI advances the spring in a particular view. For our Rust tests, I’d compare both position and velocity across different step sizes. [[9]](#ref-9)

<details>
<summary>Swift and Rust code for the comparison</summary>

I used macOS 27.2.1 on Apple silicon, Xcode 27.2, Swift 6.4.2 and Rust 1.98.1. Swift gave the same values in debug and optimized builds. Run the first example with Swift, link the second to `lil-motion` and use the third to compare the returned velocity to the change in position around 100 ms.

```swift
import SwiftUI
for b in [0.0, 0.12, -0.2] {
    let s = Spring(duration: 0.25, bounce: b)
    for n in [1, 2, 6, 12, 24] {
        var x = 0.0, v = 0.0
        for _ in 0..<n {
            s.update(value: &x, velocity: &v, target: 240.0, deltaTime: 0.1 / Double(n))
        }
        print(b, n, x, v)
    }
}
```

```rust
use lil_motion::{Spring, SpringParams};
fn main() {
    for b in [0.0, 0.12, -0.2] {
        for n in [1, 2, 6, 12, 24] {
            let mut s=Spring::from_to(0.,240.);
            for _ in 0..n {s.step(0.1/n as f32, SpringParams::new(0.25,b),1e-6);}
            println!("{b} {n} {} {}",s.value(),s.velocity());
        }
    }
}
```

```swift
import SwiftUI
let s=Spring(duration:0.25, bounce:-0.2)
for distance in [0.0, 24.0, 240.0, 480.0] {
  for dt in [0.0,1e-6,0.1] {
    var x=0.0,v=0.0
    s.update(value:&x,velocity:&v,target:distance,deltaTime:dt)
    let dx=(s.value(target:distance,time:dt+1e-6)-s.value(target:distance,time:dt-1e-6))/2e-6
    let analytic=s.velocity(target:distance,time:dt)
    print(distance,dt,"x",x,"velocity",v,"numeric slope",dx,"API",analytic)
  }
}
```

</details>

## Hit testing during a transition

A view can remain visible while it’s being removed, as in Apple’s Food Truck sample. Clipping a view can also leave a larger clickable area than you’d expect. Ole Begemann clipped a 300-point square to 100 points and found the hidden part still blocked a nearby button. Setting a rectangular `contentShape` on the smaller view fixed it. [[10]](#ref-10) [[11]](#ref-11)

When a pane closes in our app, I’d move keyboard focus immediately and stop sending clicks to the closing pane. We can still draw it until the animation finishes.

## Pros and cons

- SwiftUI can track which properties a view reads and coordinate several animations from a single state change.
- It can be hard to tell which views will run again when you add an animation. Apple’s Instruments can show which property caused an update and how much time it took. [[12]](#ref-12)

## References

<a name="ref-1"></a>**[1] Apple.** [Demystify SwiftUI, WWDC21 at 32:25](https://developer.apple.com/videos/play/wwdc2021/10022/?time=1945) · [Observation, WWDC23 at 02:07](https://developer.apple.com/videos/play/wwdc2023/10149/?time=127) · [Per-instance tracking at 07:40](https://developer.apple.com/videos/play/wwdc2023/10149/?time=460)

<a name="ref-2"></a>**[2] Apple.** [Explore SwiftUI animation, WWDC23 at 05:10](https://developer.apple.com/videos/play/wwdc2023/10156/?time=310) · [Custom layout at 10:04](https://developer.apple.com/videos/play/wwdc2023/10156/?time=604) · [Overlap at 18:45](https://developer.apple.com/videos/play/wwdc2023/10156/?time=1125) · [Transactions at 20:51](https://developer.apple.com/videos/play/wwdc2023/10156/?time=1251) · [Scoping at 24:14](https://developer.apple.com/videos/play/wwdc2023/10156/?time=1454)

<a name="ref-3"></a>**[3] Swift project.** [Recording property reads](https://github.com/swiftlang/swift/blob/83eb12448e4323abbf81b0153dced2faff02d22f/stdlib/public/Observation/Sources/Observation/ObservationTracking.swift#L55-L73) · [One-shot registration](https://github.com/swiftlang/swift/blob/83eb12448e4323abbf81b0153dced2faff02d22f/stdlib/public/Observation/Sources/Observation/ObservationTracking.swift#L132-L142) · [Observation lifetime](https://github.com/swiftlang/swift/blob/83eb12448e4323abbf81b0153dced2faff02d22f/stdlib/public/Observation/Sources/Observation/ObservationTracking.swift#L451-L484). ObservationTracking.swift, Swift 6.4.2, 83eb124.

<a name="ref-4"></a>**[4] Apple.** [Explore concurrency in SwiftUI, WWDC25 at 08:10](https://developer.apple.com/videos/play/wwdc2025/266/?time=490) · [Unifying your app’s animations](https://developer.apple.com/documentation/swiftui/unifying-your-app-s-animations)

<a name="ref-5"></a>**[5] Kyle Macomber.** [Client animation and the render server](https://x.com/kylemacomber/status/2100083999507177842). X, September 15, 2026.

<a name="ref-6"></a>**[6] Apple.** [Spring](https://developer.apple.com/documentation/swiftui/spring) · [Advancing value and velocity](https://developer.apple.com/documentation/swiftui/spring/update%28value%3Avelocity%3Atarget%3Adeltatime%3A%29) · [Animate with springs, WWDC23 at 14:27](https://developer.apple.com/videos/play/wwdc2023/10158/?time=867) · [Perceptual duration at 16:43](https://developer.apple.com/videos/play/wwdc2023/10158/?time=1003). Experiments use the macOS 27.2 SDK.

<a name="ref-7"></a>**[7] Apple.** [Persistent springs](https://developer.apple.com/documentation/swiftui/animation/spring) · [Interpolating springs](https://developer.apple.com/documentation/swiftui/animation/interpolatingspring) · [Transaction.tracksVelocity](https://developer.apple.com/documentation/swiftui/transaction/tracksvelocity)

<a name="ref-8"></a>**[8] Apple.** [Logical completion](https://developer.apple.com/documentation/swiftui/animationcompletioncriteria/logicallycomplete) · [Removal](https://developer.apple.com/documentation/swiftui/animationcompletioncriteria/removed)

<a name="ref-9"></a>**[9] 851 Labs.** [lil-motion equations](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-motion/src/lib.rs#L118-L174) · [Partition and interruption tests](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-motion/src/lib.rs#L181-L218). lil.tech 3ae1413.

<a name="ref-10"></a>**[10] Apple and objc.io.** [Food Truck transitions](https://github.com/apple/sample-food-truck/blob/3954a769e99f3cc53297d94f2b960ceb2665b3d6/App/Truck/Cards/TruckOrdersCard.swift#L24-L59) · [Order menu hit area](https://github.com/apple/sample-food-truck/blob/3954a769e99f3cc53297d94f2b960ceb2665b3d6/App/Orders/OrdersTable.swift#L72-L79). Apple sample 3954a76.  · [Transitions in SwiftUI, April 2022](https://www.objc.io/blog/2022/04/14/transitions/)

<a name="ref-11"></a>**[11] Ole Begemann and Apple.** [Clipping and hit testing, 2022](https://oleb.net/2022/clipped-hit-testing/) · [Defining a content shape](https://developer.apple.com/documentation/swiftui/view/contentshape%28_%3Aeofill%3A%29)

<a name="ref-12"></a>**[12] Apple.** [Demystify SwiftUI performance, WWDC23 at 09:15](https://developer.apple.com/videos/play/wwdc2023/10160/?time=555) · [Instruments, WWDC25 at 03:00](https://developer.apple.com/videos/play/wwdc2025/306/?time=180) · [Cause and Effect graph at 25:14](https://developer.apple.com/videos/play/wwdc2025/306/?time=1514)
