[Engine notes](../README.md) / [Research](README.md)

# Clay

[Clay](https://www.nicbarker.com/clay) is a layout library written in C. You describe a set of elements and give Clay the window size and a function for measuring text. It calculates where each element goes and returns a list of drawing commands. You can use your own renderer to draw them. [[1]](#ref-1)

**On this page**

- [How Clay calculates a layout](#how-clay-calculates-a-layout)
- [Detecting when a label changes](#detecting-when-a-label-changes)
- [Measuring a long list](#measuring-a-long-list)
- [Clicking a moving tab](#clicking-a-moving-tab)
- [Pros and cons](#pros-and-cons)
- [References](#references)

## How Clay calculates a layout

Imagine a row with a file icon, a title and a date. The icon and date have fixed widths. Clay works out how much space is left for the title, wraps the text to that width and then calculates how tall the row needs to be. [[2]](#ref-2)

The app calls `Clay_BeginLayout()`, describes the elements and calls `Clay_EndLayout()`. The result might look like this in pseudocode. [[1]](#ref-1)

```text
BeginClip(row)
DrawRectangle(background)
DrawImage(icon)
DrawText(title)
DrawText(date)
EndClip()
```

The order matters. If our renderer grouped all text at the end of the list to save drawing calls, it could draw the title outside the clip that was supposed to keep it inside the row. [[2]](#ref-2)

## Detecting when a label changes

Clay’s README suggests comparing drawing commands between frames. I tried renaming a tab from `File` to `Edit`. I used a fixed-width font measurement function and wrote the new name into the same four bytes of memory. [[3]](#ref-3)

| What I checked | First frame | Second frame |
| --- | --- | --- |
| Label at layout time | File | Edit |
| Measured width | 40 | 40 |
| Text measurement calls | 2 | 2 |
| Contents of the first command’s text buffer | File | Edit |

Clay measured the new name correctly. The problem was in my comparison. Both commands pointed to the same text buffer, so the old command now read `Edit` too. Comparing the command bytes alone would have told the renderer to skip the update.

I also doubled the width of a character while keeping the same font ID. Clay reused the old width of 40 until I cleared its measurement cache. Then it returned 80. In our engine, a text or font change needs to invalidate the corresponding measurements. [[4]](#ref-4)

<details>
<summary>C example for renaming a tab and changing the font</summary>

For each C example on this page, put `clay.h` at revision `e6cc369` next to `test.c` and run `cc -std=c99 -O2 test.c -o test && ./test`. I ran these on Apple silicon with Clang 21 at both -O0 and -O2.

```c
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <assert.h>
#define CLAY_IMPLEMENTATION
#include "clay.h"
static int measurements;
static int char_width=10;
static char label[]="File";
static void fail(Clay_ErrorData e) { fprintf(stderr,"Unexpected Clay error: %.*s\n",e.errorText.length,e.errorText.chars); exit(1); }
static Clay_Dimensions measure(Clay_StringSlice s,Clay_TextElementConfig *c,void *data) {
    measurements++;
    return (Clay_Dimensions){s.length*char_width,16};
}
static Clay_RenderCommand frame(int x,float px) {
    measurements=0;
    Clay_SetPointerState((Clay_Vector2){px,5},false);
    Clay_BeginLayout();
    bool hover=false;
    Clay_String str={.isStaticallyAllocated=false,.length=4,.chars=label};
    CLAY(CLAY_ID("space"),{.layout.sizing={CLAY_SIZING_FIXED(x),CLAY_SIZING_FIXED(20)}}){}
    CLAY(CLAY_ID("tab"),{.layout.sizing={CLAY_SIZING_FIT(0),CLAY_SIZING_FIXED(20)},.backgroundColor={255,0,0,255}}){
        hover=Clay_Hovered();
        CLAY_TEXT(str,{.fontSize=16,.textColor={0,0,0,255}});
    }
    Clay_RenderCommandArray out=Clay_EndLayout(1.f/60.f);
    Clay_ElementData tab=Clay_GetElementData(CLAY_ID("tab"));
    printf("label=%s px=%.0f x=%.0f width=%.0f hovered=%d glyph_step=%d measure_calls=%d commands=%d\n",label,px,tab.boundingBox.x,tab.boundingBox.width,hover,char_width,measurements,out.length);
    for(int i=0;i<out.length;i++) if(out.internalArray[i].commandType==CLAY_RENDER_COMMAND_TYPE_TEXT) return out.internalArray[i];
    return (Clay_RenderCommand){0};
}
int main(void){
    uint32_t bytes=Clay_MinMemorySize();
    void *memory=malloc(bytes); assert(memory);
    Clay_Initialize(Clay_CreateArenaWithCapacityAndMemory(bytes,memory),(Clay_Dimensions){160,60},(Clay_ErrorHandler){fail,0});
    Clay_SetMeasureTextFunction(measure,0);
    printf("arena=%u max_elements=%d max_words=%d\n",bytes,Clay_GetMaxElementCount(),Clay_GetMaxMeasureTextCacheWordCount());
    Clay_RenderCommand a=frame(0,10);
    Clay_RenderCommand aa=frame(0,10);
    memcpy(label,"Edit",4);
    Clay_RenderCommand b=frame(0,10);
    printf("same command bytes=%d, previous slice now reads %.*s, current reads %.*s\n",memcmp(&aa,&b,sizeof b)==0,a.renderData.text.stringContents.length,a.renderData.text.stringContents.chars,b.renderData.text.stringContents.length,b.renderData.text.stringContents.chars);
    char_width=20;
    frame(0,10);
    Clay_ResetMeasureTextCache();
    frame(0,10);
    frame(80,10);
    frame(80,10);
    frame(80,90);
    free(memory);
}
```

</details>

## Measuring a long list

I gave Clay 1,000 rows, each 20 units high, in a window with room for ten rows. Each row had a different four-digit label. I cleared the measurement cache before each run. [[5]](#ref-5) [[4]](#ref-4)

| Rows supplied to Clay | Labels measured | Text commands returned |
| --- | --- | --- |
| 1,000, draw all rows | 1,000 | 1,000 |
| 1,000, skip offscreen drawing | 1,000 | 10 |
| 12, skip offscreen drawing | 12 | 10 |

**Culling** means skipping drawing commands outside the window. **Virtualization** means only creating the rows near the visible part of the list. In the third run I supplied ten visible rows and two extra. A working scroll view would also need to account for the height of the other 988 rows.

<details>
<summary>C example for counting measurements and drawing commands</summary>

```c
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <assert.h>
#define CLAY_IMPLEMENTATION
#include "clay.h"
static int measurements;
static int labels;
static void fail(Clay_ErrorData e){fprintf(stderr,"%.*s\n",e.errorText.length,e.errorText.chars);exit(1);}
static Clay_Dimensions measure(Clay_StringSlice str, Clay_TextElementConfig* cfg,void *ctx) {
    measurements++;
    if(str.length==4)labels++;
    return (Clay_Dimensions){str.length*8,16};
}
static void rows(int count, int cull) {
    static char text[1000][5];
    Clay_SetCullingEnabled(cull);
    Clay_ResetMeasureTextCache();
    measurements=0; labels=0;
    Clay_BeginLayout();
    CLAY(CLAY_ID("list"),{.layout={.sizing={CLAY_SIZING_FIXED(160),CLAY_SIZING_FIXED(count*20)},.layoutDirection=CLAY_TOP_TO_BOTTOM}}){
        for(int i=0;i<count;i++) {
            snprintf(text[i],sizeof(text[i]),"%04d",i);
            Clay_String str={.isStaticallyAllocated=false,.length=4,.chars=text[i]};
            CLAY(CLAY_IDI("row",i),{.layout.sizing={CLAY_SIZING_FIXED(160),CLAY_SIZING_FIXED(20)}}) {
                CLAY_TEXT(str,{.fontSize=16,.textColor={255,255,255,255}});
            }
        }
    }
    Clay_RenderCommandArray out=Clay_EndLayout(1.f/60.f);
    printf("n=%d cull=%d all_calls=%d labels=%d draws=%d last_cmd_y=%.0f row_y=%.0f\n",count,cull,measurements,labels,out.length,out.internalArray[out.length-1].boundingBox.y,Clay_GetElementData(CLAY_IDI("row",count-1)).boundingBox.y);
}
int main(void) {
    uint32_t bytes=Clay_MinMemorySize();
    void *memory=malloc(bytes);assert(memory);
    Clay_Initialize(Clay_CreateArenaWithCapacityAndMemory(bytes,memory),(Clay_Dimensions){160,199},(Clay_ErrorHandler){fail,0});
    Clay_SetMeasureTextFunction(measure,0);
    rows(1000,1);rows(1000,0);rows(12,1);
    free(memory);
}
```

</details>

## Clicking a moving tab

Clay checks the pointer against the last completed layout. When I moved a tab from x = 0 to x = 80, a pointer at x = 10 still counted as hovering for one update. Clay also disables interaction by default during a position transition. Enabling that option let me keep hovering over the moving tab. [[6]](#ref-6) [[7]](#ref-7)

With the built-in easing curve, reversing a transition starts a new curve at the current position. It doesn’t preserve the previous velocity. Clay accepts custom transitions, so we could keep the behavior of our Rust springs. [[7]](#ref-7)

<details>
<summary>C example for transitions and hover</summary>

I advanced a 400 ms transition in 50 ms steps, then changed the target from 100 back to zero. The first positions were 0, 33.01, 57.81, 57.81 and 38.73.

```c
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <assert.h>
#define CLAY_IMPLEMENTATION
#include "clay.h"
static void fail(Clay_ErrorData e){fprintf(stderr,"%.*s\n",e.errorText.length,e.errorText.chars);exit(1);}
static float draw(int x,float px,bool enabled) {
    Clay_SetPointerState((Clay_Vector2){px,5},false);
    Clay_BeginLayout();
    bool hover=false;
    CLAY(CLAY_ID("space"),{.layout.sizing={CLAY_SIZING_FIXED(x),CLAY_SIZING_FIXED(20)}}){}
    CLAY(CLAY_ID("tab"),{.layout.sizing={CLAY_SIZING_FIXED(30),CLAY_SIZING_FIXED(20)},.backgroundColor={255,0,0,255},
       .transition={.handler=Clay_EaseOut,.duration=0.4f,.properties=CLAY_TRANSITION_PROPERTY_X,
       .interactionHandling=enabled ? CLAY_TRANSITION_ALLOW_INTERACTIONS_WHILE_TRANSITIONING_POSITION : CLAY_TRANSITION_DISABLE_INTERACTIONS_WHILE_TRANSITIONING_POSITION}}) {
        hover=Clay_Hovered();
    }
    Clay_RenderCommandArray out=Clay_EndLayout(.05f);
    assert(out.length==1);
    float actual=out.internalArray[0].boundingBox.x;
    printf("allow=%d target=%d px=%.3f new_left=%.3f hover=%d\n",enabled,x,px,actual,hover);
    return actual;
}
int main(void) {
    for(int i=0;i<2;i++) {
        uint32_t bytes=Clay_MinMemorySize();
        void *memory=malloc(bytes); assert(memory);
        Clay_Initialize(Clay_CreateArenaWithCapacityAndMemory(bytes,memory),(Clay_Dimensions){200,100},(Clay_ErrorHandler){fail,0});
        float x=0;
        int goals[]={0,0,100,100,100,0,0,0,0,0};
        for(int j=0;j<10;j++)x=draw(goals[j],x+10,i==1);
        Clay_SetCurrentContext(NULL);
        free(memory);
    }
}
```

</details>

## Pros and cons

- The drawing list is easy to inspect. We can check the order of text, backgrounds and clipping before opening a window.
- Clay reuses temporary memory each frame. If a background renderer is still reading the previous frame, we need to keep that data alive. The app also has to provide its own text and accessibility support. [[8]](#ref-8)

I’d keep pane sizes in `lil-layout` and use a small ordered drawing list like Clay’s. For input, the last drawn position makes sense for a click, while the final layout is useful for deciding which pane is to the right when you press an arrow key. A related distinction comes up in Clay’s interaction proposal. [[9]](#ref-9)

## References

<a name="ref-1"></a>**[1] Nic Barker.** [Clay live demo](https://www.nicbarker.com/clay) · [Overview](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/README.md#L1-L15) · [Example application loop](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/README.md#L66-L119) · [Render commands](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L787-L808). Clay source revision e6cc369, May 2026.

<a name="ref-2"></a>**[2] Nic Barker and contributors.** [Widths and text wrapping](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L2573-L2600) · [Height calculation and draw order](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L2693-L2717)

<a name="ref-3"></a>**[3] Nic Barker and contributors.** [Comparing drawing commands](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/README.md#L523-L534) · [Borrowed strings](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L197-L215) · [Text commands](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L2988-L3006)

<a name="ref-4"></a>**[4] Clay contributors.** [Measurement cache key](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L1594-L1623) · [Reusing words](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L1653-L1664) · [Measuring text](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L1713-L1748) · [Resetting the cache](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/README.md#L653-L657)

<a name="ref-5"></a>**[5] Clay contributors.** [Text declarations](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L2095-L2109) · [Visibility checks](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L2561-L2571) · [Filtering commands](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L2966-L2976) · [Culling setting](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L4915-L4919)

<a name="ref-6"></a>**[6] Clay contributors.** [Previous layout](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/README.md#L770-L778) · [Pointer traversal and clipping](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L4084-L4162)

<a name="ref-7"></a>**[7] Clay contributors.** [Transition example](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/examples/raylib-transitions/main.c#L217-L236) · [Options](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L614-L639) · [First pass](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L4612-L4617) · [Restart behavior](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L4706-L4738) · [Second pass](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L4761-L4782) · [Cubic easing](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L4977-L4995)

<a name="ref-8"></a>**[8] Clay contributors.** [Resetting temporary storage](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L4355-L4363) · [Allocating memory](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/clay.h#L2220-L2261) · [Adjusting capacity](https://github.com/nicbarker/clay/blob/e6cc36941ab2af5d81107617039d6f527a1c660b/README.md#L661-L677)

<a name="ref-9"></a>**[9] monodop.** [Interaction proposal, issue 231](https://github.com/nicbarker/clay/issues/231). January 2025.
