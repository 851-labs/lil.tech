[Engine notes](../README.md) / [Research](README.md)

# Coffee

Coffee is a Rust UI framework for macOS by Noah and Jace. They used it to build Found’er, a file browser similar to Finder. According to their benchmark, Coffee uses no external Rust crates. [[1]](#ref-1) [[2]](#ref-2)

**On this page**

- [Calling macOS from Rust](#calling-macos-from-rust)
- [Trackpad input and the display refresh rate](#trackpad-input-and-the-display-refresh-rate)
- [The Found’er benchmark](#the-founder-benchmark)
- [Pros and cons](#pros-and-cons)
- [References](#references)

## Calling macOS from Rust

The authors hadn’t published Coffee’s source when they announced it. We can inspect an earlier version of Found’er that used NativeGPUI. The examples below describe that code and a few things I tried separately in Rust. [[1]](#ref-1) [[3]](#ref-3)

Rust’s **foreign function interface** (FFI) lets you call a function provided by another library. For example, macOS already includes Core Text. This declaration lets Rust ask Core Text how many glyphs it used to draw a line. A glyph is a shape from a font. [[4]](#ref-4)

```rust
use std::ffi::c_void;

#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    fn CTLineGetGlyphCount(line: *const c_void) -> isize;
}
```

I tried this with Rust’s standard library, Core Foundation and Core Text. Here’s how the system font on this Mac displayed four strings. [[4]](#ref-4)

| Text | UTF-8 bytes | Unicode scalars | UTF-16 units | Glyphs |
| --- | --- | --- | --- | --- |
| é | 2 | 1 | 1 | 1 |
| e + accent | 3 | 2 | 2 | 1 |
| 👩‍💻 | 11 | 3 | 5 | 1 |
| ffi | 3 | 3 | 3 | 2 |

In `A👩‍💻B`, the cursor just after the emoji is at byte 12 in a Rust string. The macOS text API calls that position 6 because it counts UTF-16 units. If we use the same number in both places, we’ll move the cursor to the wrong position. The number of glyphs can also vary by font. [[4]](#ref-4)

<details>
<summary>Core Text example in Rust</summary>

On macOS, save this as `glyphs.rs` and run `rustc --edition=2024 glyphs.rs && ./glyphs`. The last example also asks Core Text for both possible cursor positions where the direction of the text changes.

```rust
use std::ffi::c_void;
type Obj = *const c_void;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithBytes(
        allocator: Obj,
        bytes: *const u8,
        len: isize,
        encoding: u32,
        external: u8,
    ) -> Obj;
    fn CFAttributedStringCreate(allocator: Obj, string: Obj, attributes: Obj) -> Obj;
    fn CFStringGetLength(string: Obj) -> isize;
    fn CFRelease(obj: Obj);
}
#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    fn CTLineCreateWithAttributedString(string: Obj) -> Obj;
    fn CTLineGetGlyphCount(line: Obj) -> isize;
    fn CTLineGetOffsetForStringIndex(line: Obj, index: isize, secondary: *mut f64) -> f64;
}
fn main() {
    for value in ["A", "é", "e\u{301}", "👩‍💻", "A👩‍💻B", "👨‍👩‍👧‍👧", "ffi", "שלום a"]
    {
        let null = std::ptr::null();
        unsafe {
            let s =
                CFStringCreateWithBytes(null, value.as_ptr(), value.len() as isize, 0x08000100, 0);
            assert!(!s.is_null());
            let a = CFAttributedStringCreate(null, s, null);
            assert!(!a.is_null());
            let line = CTLineCreateWithAttributedString(a);
            assert!(!line.is_null());
            let n = CFStringGetLength(s);
            assert_eq!(n as usize, value.encode_utf16().count());
            print!(
                "{:?} bytes {} scalars {} UTF16 {} glyphs {}  ",
                value,
                value.len(),
                value.chars().count(),
                n,
                CTLineGetGlyphCount(line)
            );
            let mut other = 0f64;
            for i in 0..=n {
                let x = CTLineGetOffsetForStringIndex(line, i, &mut other);
                print!("{i}={x:.1}");
                if other != x {
                    print!("/{other:.1}");
                }
                print!(" ");
            }
            println!();
            CFRelease(line);
            CFRelease(a);
            CFRelease(s);
        }
    }
}
```

</details>

We’d also have to manage the lifetime of native objects. In NativeGPUI, some temporary objects created during startup could stay in memory until the app quit. The fix was to give startup its own autorelease pool, which lets macOS release those objects as soon as setup finishes. [[5]](#ref-5) [[6]](#ref-6)

<details>
<summary>Testing when macOS releases temporary objects</summary>

I created 1,000 temporary objects and checked how many were still alive after setup. With only the outer pool, all 1,000 were still alive. With a smaller pool around setup, none were. Both versions released everything by the time the outer pool drained. This was a standalone Rust test.

```rust
// Standalone lifetime probe using the Objective-C runtime and Apple's Foundation.
// No AppKit, windows or application event loop. No third-party crates.
use std::ffi::{c_char, c_void};
use std::ptr;
type Id = *mut c_void;

#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {}
#[link(name = "objc")]
unsafe extern "C" {
    fn objc_getClass(name: *const c_char) -> Id;
    fn sel_registerName(name: *const c_char) -> Id;
    fn objc_msgSend(object: Id, selector: Id) -> Id; // only zero argument, object-return calls
    fn objc_autoreleasePoolPush() -> Id;
    fn objc_autoreleasePoolPop(token: Id);
    fn objc_initWeak(slot: *mut Id, value: Id) -> Id;
    fn objc_loadWeakRetained(slot: *mut Id) -> Id;
    fn objc_destroyWeak(slot: *mut Id);
    fn objc_release(object: Id);
}
fn count_live(slots: &mut [Id]) -> usize {
    let mut n = 0;
    for slot in slots {
        unsafe {
            let o = objc_loadWeakRetained(slot);
            if !o.is_null() {
                n += 1;
                objc_release(o);
            }
        }
    }
    n
}
fn run(local_pool: bool) -> [usize; 2] {
    let mut slots = [ptr::null_mut(); 1000];
    unsafe {
        let launch = objc_autoreleasePoolPush();
        let inner = local_pool.then(|| objc_autoreleasePoolPush());
        let object = objc_getClass(c"NSObject".as_ptr());
        assert!(!object.is_null());
        let new = sel_registerName(c"new".as_ptr());
        let autorelease = sel_registerName(c"autorelease".as_ptr());
        for slot in &mut slots {
            let value = objc_msgSend(object, new);
            assert!(!value.is_null());
            objc_initWeak(slot, value);
            objc_msgSend(value, autorelease);
        }
        if let Some(token) = inner {
            objc_autoreleasePoolPop(token);
        }
        let first = count_live(&mut slots);
        objc_autoreleasePoolPop(launch);
        let second = count_live(&mut slots);
        for slot in &mut slots {
            objc_destroyWeak(slot);
        }
        [first, second]
    }
}
fn main() {
    for local in [false, true] {
        let [before, after] = run(local);
        println!("local pool={local}, live at end of setup={before}, after outer drain={after}");
        assert_eq!([before, after], [if local { 0 } else { 1000 }, 0]);
    }
}
```

</details>

## Trackpad input and the display refresh rate

A NativeGPUI change describes a trackpad sending 125 updates per second to a display refreshing 120 times per second. I simulated dragging a tab at 1,000 points per second for one second. Every input moved the tab 8 points. There are a few ways to draw that motion. [[7]](#ref-7)

1. **Use the latest position.** Most frames move 8 points. Five frames receive two updates each, so they move 16 points. The speed looks uneven even though the display didn’t miss a frame.
2. **Interpolate between positions.** Waiting 8 ms lets us draw a point between two known samples. Each frame moves 8.33 points, but the tab trails the pointer.
3. **Predict the next position.** This works at constant speed. If you stop at 96 ms, the prediction puts the tab 4 points too far ahead at 100 ms. It moves back on the next frame.

<details>
<summary>Rust simulation and assumptions</summary>

Both clocks start at zero. The simulation assumes no processing delay and counts an input arriving at the frame time as available to that frame. The 115 small steps and five large steps add up to 1,000 points.

```rust
// Clock units = 1/3 ms. Position units = 1/3 pt. At 1,000 pt/s, x(t)=t.
// Periods are exactly 24 clock units for 125 Hz and 25 for 120 Hz.
// A new input at the display timestamp is available to that frame. No workload or OS delay.
use std::collections::BTreeMap;
const INPUT: i64 = 24;
const FRAME: i64 = 25;
fn sample(t: i64, stop_at: i64) -> [i64; 3] {
    let last = t.div_euclid(INPUT) * INPUT;
    let current = last.min(stop_at);
    let previous = (last - INPUT).min(stop_at);
    let delta = current - previous;
    let age = t - last;
    let held = current;
    let buffered = previous + delta * age / INPUT; // at t - INPUT
    let predicted = current + delta * age / INPUT; // at t
    [held, buffered, predicted]
}
fn main() {
    for (i, name) in ["latest", "interpolate 8ms behind", "project to now"]
        .iter()
        .enumerate()
    {
        let mut jumps = BTreeMap::new();
        let mut total_lag = 0;
        for frame in 1..=120 {
            let t = frame * FRAME;
            let x = sample(t, i64::MAX)[i];
            let prev = sample(t - FRAME, i64::MAX)[i];
            *jumps.entry(x - prev).or_insert(0) += 1;
            total_lag += t - x;
        }
        let printed = jumps
            .iter()
            .map(|(step, count)| format!("{count} × {:.3}pt", *step as f64 / 3.0))
            .collect::<Vec<_>>();
        let stop = 96 * 3;
        let x = sample(100 * 3, stop)[i];
        let x_next = sample(100 * 3 + FRAME, stop)[i];
        println!(
            "{name}: {printed:?}, mean lag {:.3}ms, stopped at 96pt: x(100ms)={:.2}pt, x(108.33ms)={:.2}pt",
            total_lag as f64 / 360.0,
            x as f64 / 3.0,
            x_next as f64 / 3.0
        );
    }
}
```

</details>

NativeGPUI can draw as it handles input, then skip a display callback if it would produce a duplicate frame. When the window is idle, NativeGPUI stops the display link and can wake the window when new work arrives. [[7]](#ref-7) [[8]](#ref-8)

Loading a thumbnail is one example. If two parts of the file browser ask for the same thumbnail, the earlier version of Found’er shares the work. It also limits both the number of cached images and their total size. [[9]](#ref-9)

## The Found’er benchmark

These are the averages Noah published for the two implementations. I could read the chart, but I couldn’t reproduce the comparison without Coffee’s source and the benchmark setup. [[2]](#ref-2) [[1]](#ref-1)

| Found’er | Coffee | GPUI |
| --- | --- | --- |
| External crates | 0 | 339 |
| App code | 226 lines | 1,238 lines |
| Cold build | 1.43 s | 19.82 s |
| Release binary | 960 KB | 9.8 MB |
| Launch to interactive | 104 ms | 197 ms |
| CPU time per scroll frame | 72 µs | 1.13 ms |
| Heap allocations while scrolling | 0 | 4,381 |
| Idle CPU ticks | 0 Hz | 60 Hz |

The 226 lines in the chart refer to the example app. The framework’s size is unknown. The earlier `founder/src` directory contains 43,497 lines across 100 Rust files, including comments and blanks. That’s a different codebase, so we can’t use those two counts to estimate how much code Coffee saves. [[10]](#ref-10) [[2]](#ref-2)

The 72 µs figure measures CPU work per frame. To check how scrolling feels, we’d also need to record when the display showed each frame and how far the content moved. The earlier project includes a resize test that records changes on screen. [[11]](#ref-11) [[12]](#ref-12) [[2]](#ref-2)

In another demo, Noah updates an app called Croissant while its window stays open. The recording doesn’t establish whether a text selection or an active drag survives the update. [[13]](#ref-13)

## Pros and cons

- Rust can use the text, graphics and window APIs that come with macOS. We can write our own bindings for just the functions we need. [[4]](#ref-4) [[12]](#ref-12)
- We’re responsible for declaring those functions correctly, managing native objects and keeping track of which calls belong on the main thread. A Windows or Linux version would need separate code. [[5]](#ref-5) [[6]](#ref-6)

For our own file browser test, I’d scroll the same list twice, once with an empty thumbnail cache and once with the images already loaded. Then I’d stop scrolling, wait for the window to go idle and load one more thumbnail to check how quickly it appears.

## References

<a name="ref-1"></a>**[1] Noah (@itsnoahd).** [Coffee announcement](https://x.com/itsnoahd/status/2132207008061263878) · [Source availability](https://x.com/itsnoahd/status/2132260723757621482) · [Platform plans](https://x.com/itsnoahd/status/2132332870286925956). X, December 13, 2026.

<a name="ref-2"></a>**[2] Noah (@itsnoahd).** [Found’er comparison chart](https://x.com/itsnoahd/status/2132207008061263878/photo/1) · [Launch context](https://x.com/itsnoahd/status/2132207008061263878). X, December 13, 2026. All values in the comparison table are the authors’ averages.

<a name="ref-3"></a>**[3] Cafekery.** [Found’er 0.1.2](https://github.com/Cafekery/NativeGPUI/releases/tag/v0.1.2) · [Application manifest](https://github.com/Cafekery/NativeGPUI/blob/63a384ce8b479c70a97db5cc7a47e638d0f891c9/founder/Cargo.toml#L1-L32) · [Public projects](https://github.com/Cafekery). The implementation we could inspect is NativeGPUI at 63a384c.

<a name="ref-4"></a>**[4] The Rust Project and Apple.** [External blocks](https://doc.rust-lang.org/reference/items/external-blocks.html) · [CTLineGetGlyphCount](https://developer.apple.com/documentation/coretext/ctlinegetglyphcount%28_:%29) · [CFStringGetLength](https://developer.apple.com/documentation/corefoundation/cfstringgetlength%28_:%29) · [Caret offsets](https://developer.apple.com/documentation/coretext/ctlinegetoffsetforstringindex%28_:_:_:%29)

<a name="ref-5"></a>**[5] Cafekery.** [Earlier launch callback](https://github.com/Cafekery/NativeGPUI/blob/63a384ce8b479c70a97db5cc7a47e638d0f891c9/crates/gpui-macos/patches/0003-finish-launching-immediately.patch#L6-L12) · [Autorelease pool fix](https://github.com/Cafekery/NativeGPUI/blob/63a384ce8b479c70a97db5cc7a47e638d0f891c9/crates/gpui-macos/patches/0007-launch-callback-pool.patch#L6-L22). NativeGPUI 63a384c.

<a name="ref-6"></a>**[6] Apple and LLVM.** [Autorelease pools](https://developer.apple.com/documentation/foundation/nsautoreleasepool) · [Objective-C memory management and weak references](https://clang.llvm.org/docs/AutomaticReferenceCounting.html)

<a name="ref-7"></a>**[7] Cafekery.** [Input cadence patch](https://github.com/Cafekery/NativeGPUI/blob/63a384ce8b479c70a97db5cc7a47e638d0f891c9/crates/gpui-macos/patches/0002-frames-with-input.patch#L7-L18) · [Drawing on input](https://github.com/Cafekery/NativeGPUI/blob/63a384ce8b479c70a97db5cc7a47e638d0f891c9/crates/gpui-macos/src/window.rs#L3081-L3094) · [Suppressing duplicate frames](https://github.com/Cafekery/NativeGPUI/blob/63a384ce8b479c70a97db5cc7a47e638d0f891c9/crates/gpui-macos/src/window.rs#L3499-L3517). NativeGPUI 63a384c. Source of the clock rates for our simulation.

<a name="ref-8"></a>**[8] Cafekery.** [Display link policy](https://github.com/Cafekery/NativeGPUI/blob/63a384ce8b479c70a97db5cc7a47e638d0f891c9/crates/gpui-macos/patches/0006-idle-display-link.patch#L6-L24) · [Window wake path](https://github.com/Cafekery/NativeGPUI/blob/63a384ce8b479c70a97db5cc7a47e638d0f891c9/crates/gpui-macos/src/window.rs#L3508-L3582). NativeGPUI 63a384c.

<a name="ref-9"></a>**[9] Cafekery.** [Visible files](https://github.com/Cafekery/NativeGPUI/blob/63a384ce8b479c70a97db5cc7a47e638d0f891c9/founder/src/views/list.rs#L515-L533) · [Thumbnail requests](https://github.com/Cafekery/NativeGPUI/blob/63a384ce8b479c70a97db5cc7a47e638d0f891c9/founder/src/thumbs.rs#L154-L208) · [Shared jobs](https://github.com/Cafekery/NativeGPUI/blob/63a384ce8b479c70a97db5cc7a47e638d0f891c9/src/system/thumbnails.rs#L113-L160) · [Cache limits](https://github.com/Cafekery/NativeGPUI/blob/63a384ce8b479c70a97db5cc7a47e638d0f891c9/src/system/thumbnails.rs#L206-L237). Found’er and NativeGPUI 63a384c.

<a name="ref-10"></a>**[10] Cafekery.** [Found’er source tree](https://github.com/Cafekery/NativeGPUI/tree/63a384ce8b479c70a97db5cc7a47e638d0f891c9/founder/src). NativeGPUI 63a384c. We counted tracked Rust files in founder/src.

<a name="ref-11"></a>**[11] Cafekery.** [Resize test](https://github.com/Cafekery/NativeGPUI/blob/63a384ce8b479c70a97db5cc7a47e638d0f891c9/scripts/perf.sh#L33-L45) · [ScreenCaptureKit comparison](https://github.com/Cafekery/NativeGPUI/blob/63a384ce8b479c70a97db5cc7a47e638d0f891c9/scripts/npcap2.swift#L29-L55). NativeGPUI 63a384c.

<a name="ref-12"></a>**[12] Apple.** [Metal drawable presentation](https://developer.apple.com/documentation/metal/mtldrawable) · [Coordinating Metal and Core Animation](https://developer.apple.com/documentation/quartzcore/cametallayer/presentswithtransaction)

<a name="ref-13"></a>**[13] Noah (@itsnoahd).** [Croissant update demo](https://x.com/itsnoahd/status/2132264561256337588). X, December 13, 2026.
