[Engine notes](../README.md) / [Research](README.md)

# Dear ImGui

Dear ImGui is an immediate-mode UI library written in C++. Each time the app updates, you call a function for each control you want to display. A button can tell you whether it was clicked right where you declare it. [[1]](#ref-1)

```cpp
if (ImGui::Button("Close")) {
    close_tab(tab.id);
}
```

Your app keeps the document and its contents. Dear ImGui remembers which control you pressed, which one has keyboard focus and the order of the tabs. The app decides when to run the next update. [[1]](#ref-1)

**On this page**

- [How a button remembers a press](#how-a-button-remembers-a-press)
- [Reordering the built-in tabs](#reordering-the-built-in-tabs)
- [Processing two clicks between frames](#processing-two-clicks-between-frames)
- [Drawing with Metal](#drawing-with-metal)
- [Pros and cons](#pros-and-cons)
- [References](#references)

## How a button remembers a press

I created two buttons, A and B. I pressed A, swapped the buttons while holding the mouse down, then released over B without moving the mouse. I ran the same test twice using different IDs. [[2]](#ref-2) [[3]](#ref-3)

| How the ID was assigned | Active after the swap | Keyboard focus | Button clicked |
| --- | --- | --- | --- |
| By position in the list | B | B | B |
| By the button’s identity | A | A | Neither |

In the first test B inherited A’s ID. In the second test, A kept the press, but the pointer was over B when I released. A normal button needs both events. Dear ImGui’s built-in tab headers select on press, so the ordinary button example is closer to a tab’s close button. [[2]](#ref-2) [[4]](#ref-4)

You can change a label without changing its ID. Everything after `###` identifies the control within the current scope. [[2]](#ref-2)

```cpp
ImGui::Button("Draft###pane42");
// On a later frame, after saving
ImGui::Button("Saved###pane42");
```

The parent matters too. When I changed only the enclosing `PushID` scope, the button lost the press. Clipping the button for one frame kept it active, while omitting its function call for one frame let Dear ImGui clear it. [[2]](#ref-2) [[5]](#ref-5)

## Reordering the built-in tabs

I then tried Dear ImGui’s own tab bar. I pressed Alpha at x = 30 and dragged it to x = 74 over Beta. These are the positions the library reported while I held the mouse still. [[4]](#ref-4) [[3]](#ref-3)

| Update | Alpha’s horizontal bounds | Beta’s horizontal bounds |
| --- | --- | --- |
| Pointer moves over Beta | 8–52 | 56–93 |
| Next update, no new input | 49–93 | 8–45 |

Dear ImGui requests the swap while checking the old tab positions. It applies the swap the next time it calculates layout. Keyboard navigation can also need an extra update to move focus after an arrow key press. [[4]](#ref-4) [[6]](#ref-6)

<details>
<summary>C++ example for the tab bar</summary>

Check out Dear ImGui at `f81df82` in a folder called `source`. Save this as `tabbar.cpp` next to that folder. Both tests on this page use the same build command, with the corresponding file name.

```sh
clang++ -std=c++17 -Isource tabbar.cpp source/imgui.cpp source/imgui_widgets.cpp source/imgui_draw.cpp source/imgui_tables.cpp source/backends/imgui_impl_null.cpp -o tabbar && ./tabbar
```

```cpp
#include "imgui.h"
#include "backends/imgui_impl_null.h"
#include <cstdio>
#include <cassert>
struct Tabs {ImVec2 min[2],max[2]; char active='-', selected='-';};
Tabs frame(const char* label) {
    ImGui_ImplNullPlatform_NewFrame();
    ImGui_ImplNullRender_NewFrame();
    auto& io=ImGui::GetIO();
    io.DisplaySize=ImVec2(400,200);
    io.DeltaTime=1.f/60.f;
    ImGui::NewFrame();
    ImGui::SetNextWindowPos({0,0}); ImGui::SetNextWindowSize({400,200});
    ImGui::Begin("Window",nullptr,ImGuiWindowFlags_NoDecoration|ImGuiWindowFlags_NoSavedSettings);
    Tabs t;
    if(ImGui::BeginTabBar("bar",ImGuiTabBarFlags_Reorderable)){
        for(int i=0;i<2;i++) {
            bool visible=ImGui::BeginTabItem(i?"Beta###b":"Alpha###a");
            t.min[i]=ImGui::GetItemRectMin(); t.max[i]=ImGui::GetItemRectMax();
            if(ImGui::IsItemActive()) t.active=char('A'+i);
            if(visible){t.selected=char('A'+i);ImGui::EndTabItem();}
        }
        ImGui::EndTabBar();
    }
    ImGui::End();
    ImGui::Render();
    printf("%s mouse=(%.0f,%.0f) A=(%.0f..%.0f) B=(%.0f..%.0f) active=%c selected=%c\n",label,io.MousePos.x,io.MousePos.y,t.min[0].x,t.max[0].x,t.min[1].x,t.max[1].x,t.active,t.selected);
    return t;
}
int main() {
    IMGUI_CHECKVERSION();
    ImGui::CreateContext();
    auto& io=ImGui::GetIO(); io.IniFilename=io.LogFilename=nullptr;
    ImGui_ImplNullPlatform_Init();ImGui_ImplNullRender_Init();
    io.AddMousePosEvent(0,0);frame("init");frame("settle"); auto t=frame("settle");
    float x1=(t.min[0].x+t.max[0].x)/2,x2=(t.min[1].x+t.max[1].x)/2,y=(t.min[0].y+t.max[0].y)/2;
    io.AddMousePosEvent(x1,y);frame("hover A");
    io.AddMouseButtonEvent(0,true);frame("down A");
    io.AddMousePosEvent(x2,y);auto cross=frame("cross B");
    auto hold=frame("hold still");frame("hold still");
    io.AddMouseButtonEvent(0,false); auto up=frame("release");
    assert(cross.min[0].x<cross.min[1].x);
    assert(hold.min[0].x>hold.min[1].x);
    assert(hold.active=='A' && up.selected=='A');
    ImGui_ImplNullRender_Shutdown();ImGui_ImplNullPlatform_Shutdown();ImGui::DestroyContext();
}
```

</details>

## Processing two clicks between frames

I queued two complete clicks before calling `NewFrame()`. By default Dear ImGui spreads conflicting changes to the same button over several updates. The first click registered on update two and the second on update four. [[7]](#ref-7)

With that option disabled, both clicks disappeared in this test. By the time the button checked its state, the mouse was up again. An app that sleeps between events also has to check whether the library has any work left. One user reported a popup that only appeared after another mouse movement. [[7]](#ref-7) [[8]](#ref-8)

<details>
<summary>C++ examples for clicks, focus and hidden controls</summary>

Save as `probe.cpp`. Use the build command above with `probe` in place of `tabbar`. These tests run without a window. They count updates and events, so they don’t measure display latency.

```cpp
#include "imgui.h"
#include "backends/imgui_impl_null.h"
#include <cassert>
#include <cstdio>
#include <string>
struct State {
    char active = '-', focus = '-', click = '-';
    bool held = false;
};
static State frame(bool stable = true, bool swap = false, int hide = 0, int scope = 1) {
    ImGui_ImplNullPlatform_NewFrame();
    ImGui_ImplNullRender_NewFrame();
    ImGuiIO& io = ImGui::GetIO();
    io.DisplaySize = { 400.f, 200.f };
    io.DeltaTime = 1.f / 60.f;
    ImGui::NewFrame();
    ImGui::SetNextWindowPos({0,0}); ImGui::SetNextWindowSize({400,200});
    ImGui::Begin("Tabs",nullptr, ImGuiWindowFlags_NoDecoration | ImGuiWindowFlags_NoSavedSettings);
    ImGui::PushID(scope);
    State st;
    for(int slot=0; slot<2; slot++) {
        const char tab=(slot ^ int(swap)) ? 'B' : 'A';
        if(tab=='A' && hide==1)continue;
        const char key=stable ? tab : char('0'+slot);
        char label[]={tab,'#','#','#',key,0};
        ImGui::SetCursorScreenPos({20.f+120.f*slot,tab=='A' && hide==2 ? 500.f : 20.f});
        if(ImGui::Button(label,{96.f,38.f})) st.click=tab;
        if(ImGui::IsItemActive()) st.active=tab;
        if(ImGui::IsItemFocused()) st.focus=tab;
    }
    ImGui::PopID();
    st.held=io.MouseDown[0];
    ImGui::End();
    ImGui::Render();
    return st;
}
static ImGuiIO& init() {
    ImGui::CreateContext();
    ImGuiIO& io=ImGui::GetIO();
    io.IniFilename=nullptr; io.LogFilename=nullptr;
    io.ConfigFlags |= ImGuiConfigFlags_NavEnableKeyboard;
    ImGui_ImplNullPlatform_Init(); ImGui_ImplNullRender_Init();
    io.AddMousePosEvent(40,30);
    frame(); frame(); frame();
    return io;
}
static void done() {
    ImGui_ImplNullRender_Shutdown(); ImGui_ImplNullPlatform_Shutdown(); ImGui::DestroyContext();
}
int main(){
    IMGUI_CHECKVERSION();
    for(bool stable : {false,true}) {
        auto& io=init();
        frame(stable);
        io.AddMouseButtonEvent(0,true);
        auto press=frame(stable);
        auto held=frame(stable,true);
        io.AddMouseButtonEvent(0,false);
        auto up=frame(stable,true);
        printf("key=%s press=%c focus=%c swappedHeld=%c focus=%c activated=%c focus=%c\n",
            stable?"tab":"slot",press.active,press.focus,held.active,held.focus,up.click,up.focus);
        done();
    }
    for(bool trickle : {true,false}){
        auto& io=init();
        io.ConfigInputTrickleEventQueue=trickle;
        for(int i=0;i<2;i++){
            io.AddMouseButtonEvent(0,true);
            io.AddMouseButtonEvent(0,false);
        }
        for(int i=1;i<=5;i++) {
            auto s=frame();
            printf("trickle=%d frame=%d held=%d active=%c click=%c\n",trickle,i,s.held,s.active,s.click);
        }
        done();
    }
    {
        auto& io=init();
        io.AddMouseButtonEvent(0,true);
        auto press=frame();
        auto reparent=frame(true,false,0,2);
        io.AddMouseButtonEvent(0,false);
        auto up=frame(true,false,0,2);
        printf("move scope alone: press=%c held=%c click=%c\n",press.active,reparent.active,up.click);
    }
    done();
    {
        auto& io=init();
        io.AddMouseButtonEvent(0,true);
        frame();
        io.AddMouseButtonEvent(0,false);
        auto up=frame();
        io.AddKeyEvent(ImGuiKey_RightArrow,true);
        auto k=frame();
        auto next=frame();
        io.AddKeyEvent(ImGuiKey_RightArrow,false);
        auto release=frame();
        printf("right arrow navigation: at rest=%c keypress=%c nextWithNoInput=%c release=%c\n",up.focus,k.focus,next.focus,release.focus);
    }
    done();
    for(int hide: {0,1,2}){
        auto& io=init();
        io.AddMouseButtonEvent(0,true);
        auto press=frame();
        frame(true,false,hide);
        auto back=frame();
        io.AddMouseButtonEvent(0,false);
        auto up=frame();
        printf("one frame %s: press=%c heldOnReturn=%c clickOnRelease=%c\n",hide==0?"visible":hide==1?"omitted":"clipped",press.active,back.active,up.click);
        done();
    }
}
```

</details>

## Drawing with Metal

On macOS the platform code translates AppKit events. `NewFrame()` processes the queued input. Calls like `Button()` handle layout and interaction and record drawing commands. `Render()` finishes the lists of triangles, textures and clipping rectangles. [[9]](#ref-9) [[10]](#ref-10)

Dear ImGui can reuse those lists on the next `NewFrame()`. Its Metal renderer first copies the vertices and indices into separate buffers. It reuses the buffers after the GPU finishes reading them. [[10]](#ref-10)

## Pros and cons

- A control and its event handling can live next to each other. The tests above exercise ordinary UI behavior without opening a window.
- Removing a control from an update can cancel a press. A list that only creates visible rows needs a way to keep an active drag alive when its row scrolls out of view.

For lil.tech I’d keep the active drag on the tab ID until release or cancellation. Before the window goes idle, I’d check for pending input, focus changes and layout work as well as running animations.

## References

<a name="ref-1"></a>**[1] Omar Cornut and contributors.** [Immediate mode](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/docs/FAQ.md#L96-L111) · [Checking item state](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui.h#L1021-L1033) · [Tab bar state](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui_internal.h#L2967-L2996). Dear ImGui 1.93.2 WIP, revision f81df82, December 2026.

<a name="ref-2"></a>**[2] Dear ImGui contributors.** [Dynamic labels](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/docs/FAQ.md#L368-L381) · [ID scopes](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/docs/FAQ.md#L414-L438) · [ID calculation](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui.cpp#L9538-L9548) · [Press and focus](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui_widgets.cpp#L625-L645) · [Release behavior](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui_widgets.cpp#L732-L768)

<a name="ref-3"></a>**[3] Dear ImGui contributors.** [Windowless example](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/examples/example_null/main.cpp#L13-L44) · [Null backends](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/backends/imgui_impl_null.cpp#L25-L49). Basis for the C++ tests below.

<a name="ref-4"></a>**[4] Dear ImGui contributors.** [Tab selection](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui_widgets.cpp#L10934-L10962) · [Requesting a reorder](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui_widgets.cpp#L10538-L10581) · [Applying the request](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui_widgets.cpp#L10165-L10186) · [Moving the tab](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui_widgets.cpp#L10583-L10612)

<a name="ref-5"></a>**[5] Dear ImGui contributors.** [Registering before clipping](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui.cpp#L11726-L11770) · [Clearing a missing ID](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui.cpp#L5779-L5798)

<a name="ref-6"></a>**[6] Dear ImGui contributors.** [Scoring keyboard targets](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui.cpp#L13856-L13878) · [Applying navigation](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui.cpp#L14238-L14251) · [Keyboard navigation flag](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui.h#L1752-L1756)

<a name="ref-7"></a>**[7] Omar Cornut and contributors.** [Input queue setting](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui.h#L2492-L2494) · [Processing input](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui.cpp#L10884-L10930) · [Remaining events](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui.cpp#L11007-L11014) · [Event data](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui_internal.h#L1647-L1671) · [Input API discussion, issue 4858](https://github.com/ocornut/imgui/issues/4858)

<a name="ref-8"></a>**[8] xevgeny and Omar Cornut.** [Delayed popup, issue 7544](https://github.com/ocornut/imgui/issues/7544) · [Idling outside Dear ImGui](https://github.com/ocornut/imgui/wiki/Implementing-Power-Save%2C-aka-Idling-outside-of-ImGui/3ea2c50a8c93074af9910d6bc4082cdefd671c83). Issue discussion, April–May 2024.

<a name="ref-9"></a>**[9] Dear ImGui contributors.** [Input capture](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/docs/FAQ.md#L180-L205) · [Backend responsibilities](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/docs/BACKENDS.md#L25-L39) · [AppKit mouse events](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/backends/imgui_impl_osx.mm#L676-L716)

<a name="ref-10"></a>**[10] Dear ImGui contributors.** [Drawing data lifetime](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/imgui.h#L413-L417) · [Apple Metal example](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/examples/example_apple_metal/main.mm#L132-L201) · [Buffer copies, clips and recycling](https://github.com/ocornut/imgui/blob/f81df82ba56d69b58adf881525f1f0ca980c3677/backends/imgui_impl_metal.mm#L244-L318)
