[Engine notes](../README.md) / [Research](README.md)

# Destiny

Cheng Lou [recommended a talk](https://x.com/_chenglou/status/2100381841710866853) by Bungie engineer Barry Genova called [Multithreading the Entire Destiny Engine](https://www.youtube.com/watch?v=v2Q_zHG3vqg). It explains how the original Destiny used several CPU cores to work on the same frame. For our UI, the closest example is resizing two panes at once. [[1]](#ref-1) [[2]](#ref-2)

**On this page**

- [How Destiny updates a frame](#how-destiny-updates-a-frame)
- [Jobs and dependencies](#jobs-and-dependencies)
- [How rendering and simulation overlap](#how-rendering-and-simulation-overlap)
- [What happens if two jobs use the same data?](#what-happens-if-two-jobs-use-the-same-data)
- [When a background task finishes late](#when-a-background-task-finishes-late)
- [Pros and cons](#pros-and-cons)
- [References](#references)

## How Destiny updates a frame

Suppose you turn the camera while another player runs across the screen. The game needs to know which buildings you can see and where to draw the player.

The buildings stay in the same place. Once the game knows which way you’re looking, it can check which ones are visible while another core calculates the player’s new position. Bungie reported that starting this work earlier cut the delay between input and the result on screen by about 2 to 4 milliseconds, depending on the console. [[3]](#ref-3) [[4]](#ref-4)

## Jobs and dependencies

A **job** is a small piece of work. One job finds the visible buildings. Another prepares the drawing commands for those buildings. The second needs the result of the first. That’s a **dependency**. [[5]](#ref-5)

Bungie’s scheduler keeps a list of jobs whose inputs are ready. When a thread is free, it takes the highest priority job on that list. [[5]](#ref-5)

When you drag a divider, both panes need their new widths before they can wrap any text. After that, neither pane needs to wait for the other to start.

```text
Calculate the two pane widths
              │
       ┌──────┴──────┐
  Wrap left      Wrap right
       └──────┬──────┘
              │
       Draw both panes
```

For example, if the left pane takes 2 ms to wrap and the right takes 3 ms, doing them one after the other takes 5 ms. With two available cores, they could finish in about 3 ms, plus the time it takes to schedule them.

<details>
<summary>How large were Destiny’s jobs?</summary>

A typical job took about 0.5 to 2 ms. Once the scheduler started a normal job, it let it finish. Smaller jobs let urgent work start sooner, but the scheduler has more jobs to manage. Bungie called a sequence of jobs that share data and run in order a job fiber. Different threads could run jobs from the same sequence. [[5]](#ref-5)

On the Xbox 360, two hardware threads shared resources on each core. Bungie kept one of those threads mostly idle so the simulation running on its sibling could finish sooner. [[2]](#ref-2)

</details>

## How rendering and simulation overlap

The simulation calculates where players move. The renderer draws them. If the renderer keeps reading the live positions, the simulation has to wait before changing them again. Bungie let the renderer take a copy and work from that. [[3]](#ref-3)

| Step | In Destiny | In our app |
| --- | --- | --- |
| Extract | Copy the data needed to draw the game world. | Save the pane rectangles and a reference to each version of the text. |
| Prepare | Use the copy to prepare the next image. | Calculate line breaks and positions for those rectangles. |
| Submit | Send drawing commands to the GPU. | Draw the panes and their text together. |

For example, a renderer drawing the tab bar only needs each tab’s title, position and selection state. It can leave the documents themselves alone.

Our `Workspace::frame()` already returns the visible rectangles. Bevy has an open-source Rust example of passing data like this to a renderer. The Destiny examples come from Bungie’s talks and slides. [[6]](#ref-6) [[7]](#ref-7) [[3]](#ref-3)

## What happens if two jobs use the same data?

One job reads the pane list to find out what you clicked. Another removes a pane. If they can run in either order, the same click could select two different panes.

Bungie had each job declare which data it could read and write. The engine checked for pairs of jobs that could run together when one might change data the other was using. This caught missing dependencies even when a particular test happened to run the jobs in the right order. [[8]](#ref-8)

In our example, we could use the pane rectangles from the frame you clicked on. Before handling the click, we’d check that the pane still exists.

## When a background task finishes late

Imagine opening a document, replacing it with another, widening the pane and then editing a sentence. Each change asks a background thread to calculate where the lines break. The app now has four requests in progress.

| Request | What the app asked the worker to lay out |
| --- | --- |
| 1. Open | First document at 320 points |
| 2. Replace | Second document at 320 points |
| 3. Resize | Second document at 640 points |
| 4. Edit | Edited second document at 640 points |

Requests 3 and 4 have the same document and width. If request 3 finishes after 4, it can put the old sentence back on screen. A small Rust test tried all 24 ways the requests could finish. Checking the pane and width still gave the wrong final layout in 12 of them. Checking the text version too gave the right result in all 24.

<details>
<summary>Rust test for all 24 completion orders</summary>

Save as `stale.rs` and run `rustc --edition=2024 stale.rs && ./stale`. The test simulates the order of the results. It counts the orders with an incorrect final layout. Accepting every result gave 18, checking the pane ID gave 16, checking the ID and width gave 12, and adding the text version gave zero. These counts don’t measure how often a real app encounters each order.

```rust
// All four layout results are pending at once. Simulate every completion order.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
struct Key {
    pane: u32,
    width: u32,
    revision: u32,
}
const REQUESTS: [Key; 4] = [
    Key {
        pane: 7,
        width: 320,
        revision: 1,
    }, // old pane, same screen slot
    Key {
        pane: 8,
        width: 320,
        revision: 1,
    }, // replacement
    Key {
        pane: 8,
        width: 640,
        revision: 1,
    }, // resized
    Key {
        pane: 8,
        width: 640,
        revision: 2,
    }, // edited, current
];
fn main() {
    let current = REQUESTS[3];
    let mut total = 0;
    let mut stale_final = [0; 4];
    let mut stale_any = [0; 4];
    for mut x in 0..256 {
        let order = std::array::from_fn::<usize, 4, _>(|_| {
            let i = x % 4;
            x /= 4;
            i
        });
        if order.iter().fold(0, |bits, &i| bits | 1 << i) != 0b1111 {
            continue;
        }
        total += 1;
        for policy in 0..4 {
            let mut installed = None;
            let mut stale = false;
            for i in order {
                let k = REQUESTS[i];
                let accept = match policy {
                    0 => true,
                    1 => k.pane == current.pane,
                    2 => (k.pane, k.width) == (current.pane, current.width),
                    _ => k == current,
                };
                if accept {
                    installed = Some(k);
                    stale |= k != current;
                }
            }
            stale_final[policy] += usize::from(installed != Some(current));
            stale_any[policy] += usize::from(stale);
        }
    }
    println!(
        "{total} completion orders, wrong final result {stale_final:?}, stale ever installed {stale_any:?}"
    );
    assert_eq!(total, 24);
    assert_eq!(stale_final, [18, 16, 12, 0]);
    assert_eq!(stale_any, [24, 24, 24, 0]);
}
```

</details>

I’d give each pane a layout version that changes whenever the text, font or width changes. When a result comes back, we only use it if the pane still exists and the version matches.

## Pros and cons

- Independent work can run at the same time. A renderer using a copy of the previous frame can keep drawing while the app handles new input.
- Copies take memory. If the renderer falls behind, it can spend time drawing old frames while you’re waiting to see the result of your last click.

Bungie kept older content working while it replaced pieces of the engine. We could do something similar by giving GPUI and our own renderer the same pane rectangles and comparing the frames they draw. [[9]](#ref-9)

## References

<a name="ref-1"></a>**[1] Cheng Lou.** [Why he recommended the talk](https://x.com/_chenglou/status/2100381841710866853) · [Scheduling on web and native](https://x.com/_chenglou/status/2100383764979609873). X, September 16, 2026.

<a name="ref-2"></a>**[2] Barry Genova, Bungie.** [Multithreading the Entire Destiny Engine](https://www.gdcvault.com/play/1022164/Multithreading-the-Entire-Destiny) · [Recording](https://www.youtube.com/watch?v=v2Q_zHG3vqg) · [The idle sibling at 17:27](https://www.youtube.com/watch?v=v2Q_zHG3vqg&t=1047s). GDC 2015, original Destiny.

<a name="ref-3"></a>**[3] Natalya Tatarchuk, Bungie.** [Destiny’s Multithreaded Rendering Architecture](https://gdcvault.com/play/1021926/Destiny-s-Multithreaded-Rendering) · [Extraction, pp. 91–98](https://advances.realtimerendering.com/destiny/gdc_2015/Tatarchuk_GDC_2015__Destiny_Renderer_web.pdf#page=91) · [Preparation, pp. 99–104](https://advances.realtimerendering.com/destiny/gdc_2015/Tatarchuk_GDC_2015__Destiny_Renderer_web.pdf#page=99) · [Submission, pp. 195–204](https://advances.realtimerendering.com/destiny/gdc_2015/Tatarchuk_GDC_2015__Destiny_Renderer_web.pdf#page=195). GDC 2015.

<a name="ref-4"></a>**[4] Natalya Tatarchuk.** [Early visibility work and the measured result, p. 98](https://advances.realtimerendering.com/destiny/gdc_2015/Tatarchuk_GDC_2015__Destiny_Renderer_web.pdf#page=98). GDC 2015. Console generations are those of the talk.

<a name="ref-5"></a>**[5] Barry Genova.** [Jobs and priorities at 06:14](https://www.youtube.com/watch?v=v2Q_zHG3vqg&t=374s) · [Job fibers at 08:22](https://www.youtube.com/watch?v=v2Q_zHG3vqg&t=502s) · [Grouping related work at 55:10](https://www.youtube.com/watch?v=v2Q_zHG3vqg&t=3310s). GDC 2015.

<a name="ref-6"></a>**[6] 851 Labs.** [Workspace::frame](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L574-L609) · [Pane and tab geometry](https://github.com/851-labs/lil.tech/blob/3ae1413b2e129491a92365d48e39fba242702af0/Rust/crates/lil-layout/src/workspace.rs#L119-L164). lil.tech 3ae1413.

<a name="ref-7"></a>**[7] Bevy contributors.** [Extract schedule](https://github.com/bevyengine/bevy/blob/477989b499decacf02fc2ad42d44ac87582ff893/crates/bevy_extract/src/extract_plugin.rs#L100-L126) · [Deferred work](https://github.com/bevyengine/bevy/blob/477989b499decacf02fc2ad42d44ac87582ff893/crates/bevy_extract/src/extract_plugin.rs#L59-L79) · [Ambiguous access](https://github.com/bevyengine/bevy/blob/477989b499decacf02fc2ad42d44ac87582ff893/crates/bevy_ecs/src/schedule/schedule.rs#L1401-L1424) · [Default reporting level](https://github.com/bevyengine/bevy/blob/477989b499decacf02fc2ad42d44ac87582ff893/crates/bevy_ecs/src/schedule/schedule.rs#L1909-L1916). Revision 477989b. Independent Rust implementation.

<a name="ref-8"></a>**[8] Barry Genova.** [Data permissions at 21:22](https://www.youtube.com/watch?v=v2Q_zHG3vqg&t=1282s) · [Object handles at 27:22](https://www.youtube.com/watch?v=v2Q_zHG3vqg&t=1642s) · [Potential overlap at 35:04](https://www.youtube.com/watch?v=v2Q_zHG3vqg&t=2104s) · [Validation costs at 40:08](https://www.youtube.com/watch?v=v2Q_zHG3vqg&t=2408s). GDC 2015.

<a name="ref-9"></a>**[9] Chris Butcher, Bungie.** [Lessons from the Core Engine Architecture of Destiny](https://www.gdcvault.com/play/1022106/Lessons-from-the-Core-Engine) · [Migration and compatibility, pp. 41–46](https://media.gdcvault.com/gdc2015/presentations/Butcher_DestinyEngine_GDC2015_final.pdf#page=41). GDC 2015.
