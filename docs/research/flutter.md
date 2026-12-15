[Engine notes](../README.md) / [Research](README.md)

# Flutter

Flutter is a UI framework written mainly in Dart, with a rendering engine written in C++. It separates describing the interface, calculating the layout and drawing it. That lets us move a focus ring over an editor without measuring the text on every frame. [[1]](#ref-1)

**On this page**

- [Widgets, elements and render objects](#widgets-elements-and-render-objects)
- [Repainting a focus ring](#repainting-a-focus-ring)
- [What Flutter can reuse](#what-flutter-can-reuse)
- [What an extra layer costs](#what-an-extra-layer-costs)
- [Hidden tabs and input](#hidden-tabs-and-input)
- [Pros and cons](#pros-and-cons)
- [References](#references)

## Widgets, elements and render objects

Say you have two editor tabs and drag the second one to the front. Flutter can create new descriptions of both tabs while keeping the cursor position and selection for each document. It uses three kinds of objects. [[1]](#ref-1) [[2]](#ref-2)

| Object | What it does |
| --- | --- |
| Widget | Describes what a tab should look like now. |
| Element | Connects that description to the existing tree and, for a stateful widget, its state. |
| Render object | Calculates sizes and positions and records what to draw. |

Flutter matches neighboring widgets by type and key. Two tabs of the same type without keys can keep their state by position. Giving each one a `ValueKey(tabId)` lets its state follow it when you reorder the tabs. [[2]](#ref-2)

## Repainting a focus ring

Changing a pane’s width can change where its text wraps. Moving a focus ring over that same pane leaves the line breaks alone. Flutter lets an animation ask a painter to draw again without rebuilding the widget or recalculating layout. [[3]](#ref-3) [[4]](#ref-4)

In this Dart example, `RingPainter` listens to the animated rectangle. The `RepaintBoundary` gives the ring its own list of drawing commands. `IgnorePointer` lets clicks reach the editor underneath. [[5]](#ref-5) [[4]](#ref-4)

```dart
Stack(fit: StackFit.expand, children: [
  editor,
  IgnorePointer(
    child: RepaintBoundary(
      child: CustomPaint(painter: RingPainter(animatedRect)),
    ),
  ),
])
```

<details>
<summary>The painter used in the example</summary>

A change to `rect` requests a repaint directly. `shouldRepaint` handles the separate case where Flutter replaces the painter object. [[4]](#ref-4)

```dart
class RingPainter extends CustomPainter {
  final Animation<Rect> rect;
  RingPainter(this.rect) : super(repaint: rect);

  @override
  void paint(Canvas canvas, Size size) {
    final border = Paint()
      ..color = const Color(0xff3478f6)
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2;
    canvas.drawRect(rect.value.deflate(1), border);
  }

  @override
  bool shouldRepaint(RingPainter old) => old.rect != rect;
}
```

</details>

Putting the boundary around the whole stack would group the editor and the ring together again. In Wonderous, the developers used the same idea to keep a timeline from repainting every time the page behind it scrolled. [[5]](#ref-5) [[6]](#ref-6)

## What Flutter can reuse

Flutter can reuse a list of drawing commands or refer to a whole group of unchanged layers. The GPU may still need to draw the pixels. In the macOS version I checked, Flutter uses Impeller by default and its Metal surface disables Flutter’s standard raster cache. It can still reuse the commands. [[7]](#ref-7)

One of Flutter’s tests fades a child over a second. Halfway through, the child’s paint method has run once. At the end it has still run just once. The layer’s opacity changed while the recorded drawing stayed the same. [[8]](#ref-8)

## What an extra layer costs

Mohammed AL-Samarraie measured a spinning indicator above ten static cards on a 60 Hz iOS device. These are the medians of three runs per version. I checked the published results. I didn’t run the benchmark on a device. [[9]](#ref-9)

| Measurement | Drawn together | Spinner in its own layer |
| --- | --- | --- |
| Frames per second | 59.5 | 59.5 |
| Average build time | 1.90 ms | 0.72 ms |
| Average raster time | 1.65 ms | 1.77 ms |
| Process CPU, as a share of one core | 36.9% | 31.3% |

Both versions displayed the same number of frames. The framework spent less time building each frame with the extra layer, while the time spent turning the commands into pixels went up slightly. If two parts usually repaint together, a separate layer may save very little. [[9]](#ref-9) [[10]](#ref-10)

## Hidden tabs and input

Flutter can stop sending animation callbacks to a hidden tab while time continues to pass. When you return to the tab, the animation may already have finished. On macOS, the app can also spend too long in a UI callback and delay input while the rendering thread continues working. [[11]](#ref-11)

A fully transparent widget can still receive clicks. During a drag, Flutter normally keeps sending events to the controls chosen when you pressed down. Closing a tab therefore needs separate rules for new clicks, the current drag and keyboard focus. [[8]](#ref-8)

## Pros and cons

- An animation can update one part of the screen while the rest of the interface reuses its layout and drawing commands.
- Each additional layer takes memory and work to manage. Fewer calls to a paint method don’t tell us how much GPU time we saved.

For lil.tech, I’d move the focus ring across a page of text and count how many times we measure that text. Once the layout is ready, the count should stay at zero. I’d repeat the test while dragging a divider, when the line breaks really do change.

## References

<a name="ref-1"></a>**[1] Flutter team.** [Inside Flutter](https://docs.flutter.dev/resources/inside-flutter) · [Architectural overview](https://docs.flutter.dev/resources/architectural-overview). Framework and engine sources below are from Flutter 3.50.3, revision 493b58a.

<a name="ref-2"></a>**[2] Flutter team.** [Matching a widget](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/widgets/framework.dart#L374-L386) · [Matching children by key](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/widgets/framework.dart#L4234-L4269)

<a name="ref-3"></a>**[3] Flutter team.** [setState](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/widgets/framework.dart#L1203-L1224) · [Build phase](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/widgets/binding.dart#L1583-L1593) · [Layout and paint order](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/rendering/binding.dart#L691-L700) · [When layout can be skipped](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/rendering/object.dart#L2869-L2889) · [SlideTransition and AnimatedPositioned](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/widgets/implicit_animations.dart#L1095-L1103)

<a name="ref-4"></a>**[4] Flutter team.** [CustomPainter listeners](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/rendering/custom_paint.dart#L43-L57) · [Registering for repaints](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/rendering/custom_paint.dart#L447-L460) · [Limits of shouldRepaint](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/rendering/custom_paint.dart#L246-L268) · [Default hit tests](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/rendering/custom_paint.dart#L556-L567) · [IgnorePointer](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/rendering/proxy_box.dart#L3749-L3753)

<a name="ref-5"></a>**[5] Flutter team.** [RepaintBoundary](https://api.flutter.dev/flutter/widgets/RepaintBoundary-class.html) · [Marking a node for paint](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/rendering/object.dart#L3344-L3369) · [Reusing a child layer](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/rendering/object.dart#L250-L293) · [Painting a boundary](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/rendering/object.dart#L1316-L1329)

<a name="ref-6"></a>**[6] Shawn Blais and gskinner.** [Flutter rendering optimization tips](https://blog.gskinner.com/archives/2022/09/flutter-rendering-optimization-tips.html) · [Wonderous timeline](https://github.com/gskinnerTeam/flutter-wonderous-app/blob/32d6c9eb14498e38f05fae4c7b158110268adec0/lib/ui/screens/artifact/artifact_search/time_range_selector/expanding_time_range_selector.dart#L221-L229). September 2022. Example at 32d6c9e.

<a name="ref-7"></a>**[7] Flutter team.** [Retained layers](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/rendering/layer.dart#L696-L716) · [macOS defaults](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/engine/src/flutter/shell/platform/darwin/macos/framework/Source/FlutterDartProject.mm#L77-L84) · [Engine settings](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/engine/src/flutter/shell/platform/darwin/macos/framework/Source/FlutterEngine.mm#L684-L694) · [Impeller Metal surface](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/engine/src/flutter/shell/gpu/gpu_surface_metal_impeller.mm#L371-L374) · [Embedded surface](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/engine/src/flutter/shell/platform/embedder/embedder_surface_metal_impeller.mm#L67-L78) · [Raster cache check](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/engine/src/flutter/shell/common/rasterizer.cc#L821-L830)

<a name="ref-8"></a>**[8] Flutter team.** [Opacity layer updates](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/rendering/proxy_box.dart#L1065-L1085) · [Fade test](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/test/widgets/animated_opacity_repaint_test.dart#L48-L82) · [Pointer behavior at zero opacity](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/widgets/transitions.dart#L562-L578) · [Gesture routing](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/gestures/binding.dart#L407-L439)

<a name="ref-9"></a>**[9] Mohammed AL-Samarraie.** [iOS results and individual runs](https://github.com/mohamedalsamrai/spinner_repro/blob/e52c585967065fd2c88c7065bf8f18925dcb382b/results/report_ios.md?plain=1#L1-L51) · [Benchmark code](https://github.com/mohamedalsamrai/spinner_repro/blob/e52c585967065fd2c88c7065bf8f18925dcb382b/lib/main.dart#L95-L108) · [Separate macOS results](https://github.com/mohamedalsamrai/spinner_repro/blob/e52c585967065fd2c88c7065bf8f18925dcb382b/results/report_macos.md?plain=1#L1-L14). December 2026, e52c585.

<a name="ref-10"></a>**[10] Flutter team.** [Paint counters](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/rendering/proxy_box.dart#L3612-L3664) · [List item tradeoffs](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/widgets/scroll_delegate.dart#L474-L485) · [Performance profiling](https://docs.flutter.dev/perf/ui-performance)

<a name="ref-11"></a>**[11] Flutter team.** [Frame scheduling](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/scheduler/binding.dart#L949-L962) · [Ticker](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/scheduler/ticker.dart#L267-L299) · [Muted ticker test](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/test/scheduler/ticker_test.dart#L60-L101) · [AnimationController](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/packages/flutter/lib/src/animation/animation_controller.dart#L934-L947) · [macOS UI execution](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/engine/src/flutter/shell/platform/darwin/macos/framework/Source/FlutterEngine.mm#L752-L789) · [Raster thread](https://github.com/flutter/flutter/blob/493b58a7f990b9f69491a0116208c713946ece77/engine/src/flutter/shell/common/shell.cc#L1444-L1457)
