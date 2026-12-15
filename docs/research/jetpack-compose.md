[Engine notes](../README.md) / [Research](README.md)

# Jetpack Compose

Jetpack Compose is Android’s declarative UI framework. If you’re dragging a tab, its position changes constantly while its title and size usually stay the same. Compose can move the tab without measuring its title again. How you write the offset determines which work it repeats. [[1]](#ref-1) [[2]](#ref-2)

**On this page**

- [Composition, layout and drawing](#composition-layout-and-drawing)
- [Dragging a tab past another tab](#dragging-a-tab-past-another-tab)
- [Interrupting a running animation](#interrupting-a-running-animation)
- [Position and velocity](#position-and-velocity)
- [Scrolling inside another scroll view](#scrolling-inside-another-scroll-view)
- [Pros and cons](#pros-and-cons)
- [References](#references)

## Composition, layout and drawing

Composition determines which elements exist. Layout measures each one and decides where it goes. Drawing determines how it looks. Compose remembers which part of that process read a particular value. [[1]](#ref-1) [[2]](#ref-2)

Suppose `x` holds the horizontal offset of a tab in density-independent pixels. These two expressions place the tab in the same spot. [[3]](#ref-3)

```kotlin
// Read x during composition.
Modifier.offset(x = x.value)

// Read x when placing the tab.
Modifier.offset { IntOffset(x.value.roundToPx(), 0) }
```

In the second version, Compose can wait until placement to read `x`. It also puts the child on its own layer so it can reuse the drawing. The AndroidX tests count these calls for the initial frame and one offset change. [[3]](#ref-3)

| Offset | Measurements | Placements | Child draw calls |
| --- | --- | --- | --- |
| Ordinary value | 1 | 2 | 2 |
| Function | 1 | 2 | 1 |

Both versions measured the child once. The difference was how often the child drew. These are the assertions in the Android tests. I didn’t run them on a device. A separate layer can also affect clipping, especially if a focus ring extends past the pane’s edges. [[3]](#ref-3) [[4]](#ref-4)

## Dragging a tab past another tab

When you press a tab, Compose remembers which controls received that press. They normally continue to receive the drag while they remain attached. A stable key lets the tab keep its identity when it changes places in the list. [[5]](#ref-5) [[6]](#ref-6)

Calvin Liang’s Reorderable library handles a case where the list order changes before layout catches up. Say a tab starts at x = 100 and you drag it 85 pixels. Its new slot starts at x = 240. The tab should stay under the pointer at x = 185, so the new offset has to be −55. [[7]](#ref-7)

```kotlin
visibleX = 100 + 85       // 185
offsetX  = visibleX - 240 // −55
```

Coordinate conversion matters too. If the pointer stays still while the tab moves, comparing the old and new local coordinates can make it look like the pointer moved. Compose converts both samples using the current coordinate system. [[5]](#ref-5)

## Interrupting a running animation

Compose’s `MutatorMutex` controls which operation can change a value. For example, dragging a tab can interrupt an animation, but an ordinary animation can’t take the tab away from you during the drag. I ran the AndroidX code on the JVM with all nine combinations of priorities. [[8]](#ref-8)

| Already running | New animation | New drag | New protected change |
| --- | --- | --- | --- |
| Animation | Replace | Replace | Replace |
| Drag | Reject | Replace | Replace |
| Protected change | Reject | Reject | Replace |

A protected change uses the highest priority, `PreventUserInput`. When I delayed the old animation’s cleanup, the new drag had to wait for that cleanup even though the animation had been cancelled. For our tab bar, I’d keep slow cleanup out of the drag handler. [[8]](#ref-8)

<details>
<summary>Kotlin test for the priority table</summary>

This example uses the AndroidX Foundation and Kotlin coroutines APIs. It checks the order in which operations run. It doesn’t measure input latency on an Android device.

```kotlin
import androidx.compose.foundation.*
import kotlinx.coroutines.*
fun main() = runBlocking {
    val startNow = CoroutineStart.UNDISPATCHED
    for (first in MutatePriority.entries) {
        for (second in MutatePriority.entries) {
            val owner = MutatorMutex()
            var entered = false
            var cleaned = false
            val active = launch(start=startNow) {
                owner.mutate(first) {
                    try { awaitCancellation() } finally { cleaned = true }
                }
            }
            val incoming = launch(start=startNow) {
                owner.mutate(second) {
                    entered = true
                    check(cleaned)
                }
            }
            incoming.join()
            println("$first -> $second: ${if (entered) "replaced" else "rejected"} firstActive=${active.isActive}")
            check(entered == (second >= first))
            check(active.isActive != entered)
            active.cancelAndJoin()
        }
    }
    val owner = MutatorMutex()
    val log = mutableListOf<String>()
    val exiting = CompletableDeferred<Unit>()
    val letGo = CompletableDeferred<Unit>()
    val settle = launch(start=startNow) {
        owner.mutate(MutatePriority.Default) {
            log.add("settling")
            try { awaitCancellation() } finally {
                withContext(NonCancellable) {
                    log.add("cleanup started")
                    exiting.complete(Unit)
                    letGo.await()
                    log.add("cleanup finished")
                }
            }
        }
    }
    val grab = launch(start=startNow) {
        owner.mutate(MutatePriority.UserInput) { log.add("drag started") }
    }
    exiting.await()
    check(grab.isActive && !log.contains("drag started"))
    check(!owner.tryMutate { error("entered a busy resource") })
    val stale = launch(start=startNow) {
        owner.mutate(MutatePriority.Default) { error("old timer ran") }
    }
    stale.join()
    check(stale.isCancelled)
    log.add("timer rejected")
    letGo.complete(Unit)
    joinAll(settle,grab)
    println(log.joinToString(" → "))
    check(log==listOf("settling","cleanup started","timer rejected","cleanup finished","drag started"))
}
```

</details>

## Position and velocity

Compose’s `Animatable` normally uses the current velocity when you change its target. I ran AndroidX’s spring calculation separately with the same 0 to 240 example as Rune and SwiftUI. After 100 ms the position was 171.70. I then changed the target to zero. [[9]](#ref-9)

| At 108.33 ms | Position | Direction |
| --- | --- | --- |
| Keep the previous velocity | 176.72 | Still opening |
| Reset velocity to zero | 168.42 | Closing |

The timestamp matters too. At 41.67 ms the position was 67.58. Rounding the time down to 41 ms gave 66.11. This version of Compose uses high-resolution time by default. [[9]](#ref-9)

<details>
<summary>Spring settings and Kotlin calculation</summary>

I compiled the linked `SpringSimulation.kt` with a small test in the same package, using damping ratio 1 and stiffness (2π / 0.25)². These are calculations from the solver. No window was involved.

```kotlin
package androidx.compose.animation.core
import kotlin.math.*
object Spring {const val StiffnessVeryLow=50f;const val DampingRatioNoBouncy=1f}
const val SecondsToMillis=1000L
const val SecondsToNanos=1000000000L
fun throwIllegalArgumentException(msg:String): Nothing=throw IllegalArgumentException(msg)
fun main(){
    val s = SpringSimulation(240f).apply{ stiffness=(2*PI/0.25).pow(2).toFloat(); dampingRatio=1f}
    val before=s.updateValuesNanos(0f,0f,100000000L)
    println("100 ms x=${before.value} v=${before.velocity}")
    s.finalPosition=0f
    for (v in listOf(before.velocity,0f)){
        val after=s.updateValuesNanos(before.value,v,8333333L)
        println("108.333 ms x=${after.value} v=${after.velocity}")
    }
    s.finalPosition=240f
    println("60 Hz time for 100 ms in 6 truncated delta intervals: ${s.updateValues(0f,0f,6*16L).value}")
    for (i in 1..8){
        val ns=(i*1e9/120).roundToLong()
        val x=s.updateValuesNanos(0f,0f,ns).value
        val y=s.updateValues(0f,0f,ns/1000000L).value
        println("frame $i elapsed $ns ns, precise $x vs truncated $y diff=${x-y}")
    }
}
```

</details>

## Scrolling inside another scroll view

Suppose you scroll 36 pixels. The outer view uses 8 to collapse a header. The list uses 18 before reaching its end. Compose offers the remaining 10 to the parent. Each view reports how much of the scroll it used so the same distance doesn’t get counted twice. [[10]](#ref-10)

## Pros and cons

- Separating measurement from placement lets a tab move without repeatedly measuring the same label.
- Where you read a value can affect performance. If you read the position while building the tab, Compose can run that code again for every movement.

I’d keep our tab title, its measured width and its current x position separate. A drag changes x. A rename might change all three.

## References

<a name="ref-1"></a>**[1] Android Developers.** [Compose phases](https://developer.android.com/develop/ui/compose/phases) · [Compose performance codelab](https://developer.android.com/codelabs/jetpack-compose-performance)

<a name="ref-2"></a>**[2] Zach Klipp and AndroidX contributors.** [Introduction to the Compose Snapshot system](https://blog.zachklipp.com/introduction-to-the-compose-snapshot-system/) · [Observing layout state](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/node/OwnerSnapshotObserver.kt#L35-L114) · [Observing draw state](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/node/NodeCoordinator.kt#L556-L579). AndroidX revision d68e23b throughout.

<a name="ref-3"></a>**[3] AndroidX contributors.** [OffsetNode](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/foundation/foundation-layout/src/commonMain/kotlin/androidx/compose/foundation/layout/Offset.kt#L187-L211) · [OffsetPxNode](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/foundation/foundation-layout/src/commonMain/kotlin/androidx/compose/foundation/layout/Offset.kt#L247-L270) · [Android device tests](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/foundation/foundation-layout/src/androidDeviceTest/kotlin/androidx/compose/foundation/layout/OffsetTest.kt#L364-L450)

<a name="ref-4"></a>**[4] AndroidX contributors.** [GraphicsLayerModifier](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/graphics/GraphicsLayerModifier.kt#L42-L61) · [Clipping and semantics](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/node/NodeCoordinator.kt#L646-L679)

<a name="ref-5"></a>**[5] Android Developers and AndroidX contributors.** [Gestures](https://developer.android.com/develop/ui/compose/touch-input/pointer-input/understand-gestures) · [Pointer routing](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/input/pointer/PointerInputEventProcessor.kt#L80-L120) · [Coordinate conversion](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/input/pointer/HitPathTracker.kt#L531-L571)

<a name="ref-6"></a>**[6] Android Developers and AndroidX contributors.** [Keys in lists](https://developer.android.com/develop/ui/compose/lists#item-keys) · [Default keys](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/foundation/foundation/src/commonMain/kotlin/androidx/compose/foundation/lazy/layout/LazyLayoutItemProvider.kt#L70-L86)

<a name="ref-7"></a>**[7] Calvin Liang.** [Reorderable, drag translation](https://github.com/Calvin-LL/Reorderable/blob/66de5751227c440bcdbd63acc94999231ed67487/reorderable/src/commonMain/kotlin/sh/calvin/reorderable/ReorderableLazyCollection.kt#L304-L331) · [Predicting a new slot](https://github.com/Calvin-LL/Reorderable/blob/66de5751227c440bcdbd63acc94999231ed67487/reorderable/src/commonMain/kotlin/sh/calvin/reorderable/ReorderableLazyCollection.kt#L619-L658). Revision 66de575.

<a name="ref-8"></a>**[8] AndroidX contributors.** [MutatorMutex](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/foundation/foundation/src/commonMain/kotlin/androidx/compose/foundation/MutatorMutex.kt#L29-L132) · [JVM atomics](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/foundation/foundation/src/jvmAndAndroidMain/kotlin/androidx/compose/foundation/ActualJvm.jvmAndAndroid.kt#L17-L24) · [Cancellation](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/foundation/foundation/src/jvmAndAndroidMain/kotlin/androidx/compose/foundation/internal/PlatformOptimizedCancellationException.jvmAndAndroid.kt#L17-L30) · [Catching a moving control](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/foundation/foundation/src/commonMain/kotlin/androidx/compose/foundation/gestures/Draggable.kt#L182-L193) · [Drag priority](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/foundation/foundation/src/commonMain/kotlin/androidx/compose/foundation/gestures/Draggable.kt#L329-L340) · [DefaultDraggableState](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/foundation/foundation/src/commonMain/kotlin/androidx/compose/foundation/gestures/Draggable.kt#L1313-L1331)

<a name="ref-9"></a>**[9] AndroidX contributors.** [Animatable velocity](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/animation/animation-core/src/commonMain/kotlin/androidx/compose/animation/core/Animatable.kt#L194-L247) · [Bounds and cancellation](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/animation/animation-core/src/commonMain/kotlin/androidx/compose/animation/core/Animatable.kt#L303-L366) · [SpringSimulation](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/animation/animation-core/src/commonMain/kotlin/androidx/compose/animation/core/SpringSimulation.kt#L92-L179) · [Time conversion](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/animation/animation-core/src/commonMain/kotlin/androidx/compose/animation/core/FloatAnimationSpec.kt#L146-L179) · [Time precision flag](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/animation/animation-core/src/commonMain/kotlin/androidx/compose/animation/core/ComposeAnimationCoreFlags.kt#L55-L65)

<a name="ref-10"></a>**[10] AndroidX contributors.** [Scroll distance](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/foundation/foundation/src/commonMain/kotlin/androidx/compose/foundation/gestures/Scrollable.kt#L660-L696) · [Nested scroll order](https://github.com/androidx/androidx/blob/d68e23b37299bbf863f39044e3041f7b21c05db9/compose/ui/ui/src/commonMain/kotlin/androidx/compose/ui/input/nestedscroll/NestedScrollNode.kt#L81-L116)
