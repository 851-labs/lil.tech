[Engine notes](../README.md) / [Research](README.md)

# Pretext

Pretext is a TypeScript library by Cheng Lou for measuring and wrapping text. When you drag a divider, the width of the pane can change on every frame while the text and font stay the same. Pretext measures the text once, then reuses those measurements to work out where each line ends. [[1]](#ref-1)

**On this page**

- [Preparing a paragraph](#preparing-a-paragraph)
- [Comparing the line breaks with Core Text](#comparing-the-line-breaks-with-core-text)
- [When to measure the text again](#when-to-measure-the-text-again)
- [Keeping your place while the text wraps](#keeping-your-place-while-the-text-wraps)
- [What can change when the height stays the same?](#what-can-change-when-the-height-stays-the-same)
- [Where does one piece of text end?](#where-does-one-piece-of-text-end)
- [How much work remains during a drag?](#how-much-work-remains-during-a-drag)
- [Pros and cons](#pros-and-cons)
- [References](#references)

## Preparing a paragraph

```typescript
const text = prepare("A wide pane can become a narrow pane.", "16px Helvetica")

// Call this part again when the pane changes width.
const { height } = layout(text, paneWidth - padding, 20)
```

`prepare` finds the places where the paragraph can break and asks the browser’s Canvas API how wide the pieces are. `layout` uses those widths to count the lines that fit. With a line height of 20, three lines take 60 pixels. [[1]](#ref-1) [[2]](#ref-2)

If you’re drawing the text yourself, you can also ask for the range of characters on each line and build the strings for just the lines on screen. [[3]](#ref-3)

## Comparing the line breaks with Core Text

I used this sentence in 16-point Helvetica. The first test let Pretext decide where to wrap, using a small adapter that asked Core Text for the width of each piece. The second let Core Text wrap the entire paragraph. [[4]](#ref-4) [[5]](#ref-5)

**A wide pane can become a narrow pane while the user keeps reading this line.**

| Pane width | Pretext with the adapter | Core Text |
| --- | --- | --- |
| 556 pt | 2 lines | 2 lines |
| 557 pt | 2 lines | 1 line |
| 558 pt | 1 line | 1 line |

The difference came from the first two characters. Measured separately, the A and the space added up to 15.12 points. Measured together, they took 14.24. The font adjusts the space between the two characters. That adjustment is called **kerning**.

The measurements for the pieces added up to 557.67 points. The whole sentence measured 556.80 points. At a width of 557 points, that was enough to put the last word on a second line. Turning off kerning made the two widths agree.

Pretext made 37 measurement calls during preparation and no more as I tried 601 widths. The two versions disagreed on line count at three widths. This was one sentence with a minimal adapter. Pretext has additional checks in browsers, and longer URLs gave quite different results in this test. [[4]](#ref-4)

<details>
<summary>Code and results for the Core Text comparison</summary>

On macOS I used Bun 1.4.5 and Pretext at `6ed1edd` in a folder called `src`. Save the examples as `ct.c`, `probe.ts` and `check.c` in the folder containing `src`. I also ran the 191 upstream layout tests, which all passed.

The English sentence differed at 193, 286 and 557 points. A second sentence containing a long URL differed at 147 of 341 widths from 60 to 400. Neither comparison measures browser performance.

```sh
git -C src rev-parse HEAD
xcrun clang -O2 -framework CoreText -framework CoreFoundation -dynamiclib ct.c -o ct.dylib
bun --no-install probe.ts
xcrun clang -O2 -framework CoreText -framework CoreFoundation check.c -o check
./check
(cd src && bun --no-install test src/layout.test.ts)
```

```c
#include <CoreText/CoreText.h>
#include <CoreFoundation/CoreFoundation.h>
#include <string.h>
#include <assert.h>
static CFAttributedStringRef attr(char *s, int face) {
    CFStringRef text = CFStringCreateWithBytes(NULL, (const UInt8*)s, strlen(s), kCFStringEncodingUTF8, false);
    CTFontRef f=CTFontCreateWithName(face?CFSTR("Menlo"):CFSTR("Helvetica"),16,NULL);
    CFStringRef name=CTFontCopyPostScriptName(f);
    assert(CFEqual(name,face?CFSTR("Menlo-Regular"):CFSTR("Helvetica")));
    CFRelease(name);
    const void* keys[]={kCTFontAttributeName};
    const void* vals[]={f};
    CFDictionaryRef attrs=CFDictionaryCreate(NULL,keys,vals,1,&kCFTypeDictionaryKeyCallBacks,&kCFTypeDictionaryValueCallBacks);
    CFAttributedStringRef result=CFAttributedStringCreate(NULL,text,attrs);
    CFRelease(attrs); CFRelease(text); CFRelease(f); return result;
}
double width(char *s, int face) {
    CFAttributedStringRef a=attr(s,face);
    CTLineRef l=CTLineCreateWithAttributedString(a);
    double w=CTLineGetTypographicBounds(l,NULL,NULL,NULL);
    CFRelease(l); CFRelease(a); return w;
}
int lines(char*s,int face,double limit) {
    CFAttributedStringRef a=attr(s,face); CTTypesetterRef t=CTTypesetterCreateWithAttributedString(a);
    CFIndex index=0; int count=0;
    while(index<CFAttributedStringGetLength(a)){
        CFIndex delta=CTTypesetterSuggestLineBreak(t,index,limit);
        if(delta<=0){count=-1;break;} index+=delta;count++;
    }
    CFRelease(t);CFRelease(a);return count;
}
```

```typescript
import {dlopen, FFIType} from 'bun:ffi'
const {symbols}=dlopen('./ct.dylib',{width:{args:['ptr','i32'],returns:'f64'},lines:{args:['ptr','i32','f64'],returns:'i32'}})
const bytes=(s:string)=>Buffer.from(s+'\0')
let face=0,calls=0
globalThis.OffscreenCanvas=class {getContext(){return {font:'',measureText(s:string){calls++; return {width:symbols.width(bytes(s),face)}}}}} as any
const {prepare,layout,prepareWithSegments,layoutWithLines,clearCache,setLocale}=await import('./src/src/layout.ts')
setLocale('en')
const f='16px Helvetica'
const s='A wide pane can become a narrow pane while the user keeps reading this line.'
const a=prepare(s,f)
console.log('cold',calls)
const cold=calls
let diff=[],tr=[]
for(let w=120;w<=720;w++){
 const {lineCount}=layout(a,w,20), compare=symbols.lines(bytes(s),0,w)
 if(lineCount!==compare)diff.push([w,lineCount,compare])
 if(!tr.length||tr.at(-1)[1]!==lineCount)tr.push([w,lineCount])
}
console.log('resized over 601 widths, measure calls',calls-cold,'diffs with independent Core Text line count',diff.length,diff.slice(0,3),'thresholds',tr)
const b=prepare(s,f)
console.log('re-prepare same string calls',calls-cold)
face=1 // retain the same external font label to simulate a new resolved face
const stale=prepare(s,f)
console.log('swapped backend font, no clear, measure calls',calls-cold)
clearCache()
const fresh=prepare(s,f)
for (const w of [140,160,180,200,220,240,260,280,300,320,360,450,600]) console.log('face replacement',w,'old',layout(a,w,20).lineCount,'stale',layout(stale,w,20).lineCount,'fresh',layout(fresh,w,20).lineCount,'CT',symbols.lines(bytes(s),1,w))
face=0;clearCache()
for(const s of ['A very long line ending in spaces.','Hello,世界！A 👩‍💻 message.','The link https://example.com/only/one/long/path needs wrapping.','English العربية with שלום and more English Words','Hello World. It is a fine day.','What year is it? 2026–2027.','Initials ABC-DE XYZ.','A/B/C/D/E/F/G/H/I/J/K/L/M/N/O/P.','AB\u00adCD EF','これは、テキストのテストです。編集します。']){
 const a=prepareWithSegments(s,f); let mismatches=[];
 for(let w=60;w<=400;w++){
    let ct=symbols.lines(bytes(s),0,w),lt=layout(a,w,20).lineCount
    if(ct!==lt)mismatches.push([w,ct,lt])
 }
 console.log('vs CT',s,mismatches.length,mismatches[0],mismatches.length?layoutWithLines(a,mismatches[0][0],20).lines.map(r=>r.text):'')
}
clearCache()
const r=prepareWithSegments(s,f)
console.log('whole width',symbols.width(bytes(s),0),'sum of Pretext widths',Array.from(r.widths).reduce((a,b)=>a+b,0),'segments',r.segments.length,'max line width',layoutWithLines(r,720,20).lines[0].width)
console.log('557',layoutWithLines(r,557,20).lines.map(x=>[x.width,x.text]))
console.log('558',layoutWithLines(r,558,20).lines.map(x=>[x.width,x.text]))
for(const w of [556,557,557.1,557.2,557.3,557.4,557.5,557.6,557.7,557.8,557.9,558])console.log('compare',w,symbols.lines(bytes(s),0,w),layout(r,w,20).lineCount)
let previous=0, prefix=''
for (let i=0;i<r.segments.length;i++){
  prefix+=r.segments[i]
  const whole=symbols.width(bytes(prefix),0)
  const diff=whole-previous-r.widths[i]
  if(diff) console.log('advance delta at',JSON.stringify([r.segments[i-1],r.segments[i]]),diff,whole)
  previous=whole
}
```

```c
#include "ct.c"
#include <stdio.h>
double unkerned(char* s) {
   CFAttributedStringRef a=attr(s,0);
   CFMutableAttributedStringRef b=CFAttributedStringCreateMutableCopy(NULL,0,a);
   int z=0;
   CFNumberRef zero=CFNumberCreate(NULL,kCFNumberIntType,&z);
   CFAttributedStringSetAttribute(b,CFRangeMake(0,CFAttributedStringGetLength(a)),kCTKernAttributeName,zero);
   CTLineRef l=CTLineCreateWithAttributedString(b);
   double w=CTLineGetTypographicBounds(l,NULL,NULL,NULL);
   CFRelease(l); CFRelease(a); CFRelease(zero); CFRelease(b); return w;
}
int main(void){
 const char* sample[]={"A"," ","A ","A wide pane can become a narrow pane while the user keeps reading this line."};
 for(int i=0;i<4;i++) printf("'%s' %.8f %.8f\n",sample[i],width((char*)sample[i],0),unkerned((char*)sample[i]));
}
```

</details>

## When to measure the text again

I changed the font in the adapter from Helvetica to Menlo but kept the same font name in the request. At 320 points the cached paragraph still took two lines. Clearing the measurement cache and preparing it again gave three lines. The old paragraph still held its own copy of the measurements. [[6]](#ref-6)

| What changed | What our engine could reuse |
| --- | --- |
| The focus ring moved | The paragraph and all of its line breaks. |
| The divider moved | The prepared paragraph. Recalculate line breaks for the new width. |
| The text changed | Other paragraphs. Measure the edited paragraph again. |
| The font or spacing changed | Rebuild the affected measurements and the paragraphs that use them. |

## Keeping your place while the text wraps

Suppose you’re reading message 80. When you narrow the pane, ten earlier messages each gain a 20-point line. If the scroll position stays the same, the message you’re reading moves down 200 points.

Pretext’s chat demo remembers a visible message and its distance from the top. After wrapping, it adjusts the scroll position to keep that message in place. For a long document I’d remember the character you were reading, since the top of its paragraph might be several screens away. [[7]](#ref-7)

## What can change when the height stays the same?

At 177 pixels wide, the second line of “Drag the divider to resize this pane.” starts with “resize”. Widen the pane by one pixel and that word moves up. The paragraph is still 48 pixels tall.

| Pane width | First line | Second line | Height |
| --- | --- | --- | --- |
| 131–177 px | Drag the divider to | resize this pane. | 48 px |
| 178–207 px | Drag the divider to resize | this pane. | 48 px |
| 208–251 px | Drag the divider to resize this | pane. | 48 px |

I compared Pretext with Chrome’s own wrapping in 16 px Arial at a line height of 24 px. At all 401 integer widths from 80 to 480 pixels, the heights matched and every visible character fell on the same line in both tests. My Rust test with 16-point Arial in Core Text found the same six arrangements. The table shows the three with two lines. [[5]](#ref-5) [[9]](#ref-9)

Pretext split the sentence into 13 pieces and called `measureText` 39 times. It made no further calls while trying all 401 widths. Replacing “this” with “your” and preparing the sentence again took four more calls.

**A test for our divider.** Find the width where “resize” moves to a new line in the current font. Drag the divider one pixel either way and click the word each time. The height can stay the same while the clickable text moves. Check each click against a fresh layout. [[5]](#ref-5) [[9]](#ref-9)

## Where does one piece of text end?

**Highlighting a letter.** I split AVATAR into adjacent spans, A and VATAR, in the same font. Chrome preserved the kerning and the word fit in 60 pixels. Pretext measured each rich text item separately. Together they took 60.45 pixels against 59.27 for the whole word, enough to cause a wrap. I’d shape the word once and draw a search highlight over the matching letters. [[10]](#ref-10) [[11]](#ref-11)

**A change of direction.** In `Drag אבג 12`, the space before the Hebrew letters ends at index 5. Core Text gave two caret positions there, 39.125 and 85.430 points from the left. A Pretext range alone can’t tell us which to use. I’d map Rust byte offsets to Core Text’s UTF-16 offsets and track which side of the boundary the caret follows. [[10]](#ref-10) [[11]](#ref-11) [[12]](#ref-12)

**A pane closing.** Core Text drew 👩‍💻 as one 21-point glyph. Even at five points wide it kept all five UTF-16 units on one line. We need to clip the glyph to the moving pane. In Chrome, Pretext read a hidden element once to correct the emoji width and got 20 pixels. [[5]](#ref-5) [[12]](#ref-12) [[13]](#ref-13)

<details>
<summary>Repeat the 401 widths and the rich text tests in Chrome</summary>

I used macOS 27.2.1, Chrome 159.0.8154.59 in headless mode, a device pixel ratio of 1, Bun 1.4.5 and Python 3. In an empty folder, check out Pretext at the revision below. Save the next three blocks beside the `pretext` folder as `focused.ts`, `focused.html` and `focus.sh`. Run `sh focus.sh` there. [[9]](#ref-9) [[10]](#ref-10)

```sh
git clone https://github.com/chenglou/pretext.git pretext
git -C pretext checkout 6ed1edd294698374ab2fb0d3eb36276527084879
```

```typescript
import { clearCache, layout, layoutWithLines, measureNaturalWidth, prepare, prepareWithSegments } from './pretext/src/layout.ts'
import { measureRichInlineStats, prepareRichInline } from './pretext/src/rich-inline.ts'

const report: string[] = []
const font = '16px Arial'
const text = 'Drag the divider to resize this pane.'
let measures = 0, rectReads = 0
for (const proto of [CanvasRenderingContext2D.prototype, OffscreenCanvasRenderingContext2D.prototype]) {
  const original = proto.measureText
  proto.measureText = function(str) { measures++; return original.call(this, str) }
}
const readRect = Element.prototype.getBoundingClientRect
Element.prototype.getBoundingClientRect = function() { rectReads++; return readRect.call(this) }
report.push('UA = ' + navigator.userAgent + ', DPR = ' + devicePixelRatio)
const p = prepareWithSegments(text, font)
report.push(JSON.stringify(text) + ', ' + font + ', 24px line height, ' + p.segments.length + ' segments, ' + measures + ' calls to measureText')
measures = rectReads = 0
const widths = Array.from({length:401}, (_,i) => i + 80)
const counts = widths.map(w => layout(p, w, 24).lineCount)
const transitions = widths.flatMap((w,i) => counts[i] === counts[i-1] ? [] : [[w,counts[i]]])
report.push('401 widths from 80 to 480px, [width, line count] at transitions = ' + JSON.stringify(transitions))
report.push('layout made ' + measures + ' calls to measureText and ' + rectReads + ' element rectangle reads')
report.push('At 160px, [line text, width] = ' + JSON.stringify(layoutWithLines(p, 160, 24).lines.map(l => [l.text,l.width])))
const div = document.createElement('div')
document.body.appendChild(div)
div.style.cssText = 'font:' + font + '; line-height:24px; overflow-wrap:break-word'
div.textContent = text
let wrongHeights = 0, wrongLines = 0, lastCuts = ""
for (const [i,w] of widths.entries()) {
  div.style.width = w + 'px'
  if (div.offsetHeight !== counts[i]*24) wrongHeights++
  // Compare the actual row of every visible letter with the predicted row.
  const range = document.createRange(), top = div.getBoundingClientRect().top
  let offset = 0, wrongLine = false
  const lines = layoutWithLines(p,w,24).lines
  const cuts = lines.map(l => l.text).join('|')
  if (cuts !== lastCuts) report.push(w + 'px breaks = ' + cuts)
  lastCuts = cuts
  for (const [row,line] of lines.entries()) {
    for (const ch of line.text) {
      if (ch !== ' ') {
        range.setStart(div.firstChild!, offset)
        range.setEnd(div.firstChild!, offset+1)
        if (Math.floor((range.getBoundingClientRect().top-top)/24) !== row) wrongLine = true
      }
      offset++
    }
  }
  if (offset !== text.length || wrongLine) wrongLines++
}
report.push('Compared against DOM, wrong heights = ' + wrongHeights + ', widths with any misplaced visible letter = ' + wrongLines)
measures = rectReads = 0
prepareWithSegments(text.replace('this','your'), font)
report.push('Re-preparing after this → your used ' + measures + ' calls to measureText')
clearCache()
measures = rectReads = 0
report.push('Old handle after clearCache() at 160px = ' + layout(p,160,24).height + 'px with ' + measures + ' calls to measureText')
const emoji = prepareWithSegments('👩‍💻',font)
report.push('Preparing 👩‍💻 read ' + rectReads + ' element rectangle(s), measured width = ' + measureNaturalWidth(emoji) + ', lines at 5px = ' + layout(emoji,5,24).lineCount)
for (const [str,cut,w] of [['AV',1,21],['لا',1,10],['AVATAR',1,60],['Save AV',6,61]] as const) {
  const pieces = [str.slice(0,cut),str.slice(cut)]
  const rich = prepareRichInline(pieces.map(text => ({font,text})))
  const plain = prepare(str, font)
  div.replaceChildren(...pieces.map(part => {
    const span = document.createElement('span')
    span.textContent = part
    return span
  }))
  div.style.width = w+'px'
  report.push(JSON.stringify(pieces) + ' at ' + w + 'px, widths plain/rich = ' + measureNaturalWidth(plain) + '/' + measureRichInlineStats(rich,1000).maxLineWidth + ', line counts plain/rich/two native spans = ' + [layout(plain,w,24).lineCount,measureRichInlineStats(rich,w).lineCount,div.offsetHeight/24].join('/'))
}
div.remove()
document.getElementById('output')!.textContent = report.join('\n')
```

```html
<!DOCTYPE html><html lang="en"><meta charset="utf-8"><body><pre id="output"></pre><script>window.onerror = (m,s,l,c,e)=>document.getElementById('output').textContent = m+'@'+s+':'+l+':'+c+'\n'+e.stack</script><script src="./focused.js"></script></body></html>
```

```sh
#!/bin/sh
set -eu
bun build ./focused.ts --target=browser --outfile=./focused.js >/dev/null
'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome' --user-data-dir="$PWD/.temporary-profile" --no-first-run --no-default-browser-check --disable-background-networking --disable-sync --disable-default-apps --disable-component-update --disable-extensions --disable-gpu --headless --dump-dom "file://$PWD/focused.html" >focused-result.html 2>focused-chrome.log
python3 - <<'PY'
import html, pathlib, re
markup = pathlib.Path('focused-result.html').read_text()
summary = html.unescape(re.search('<pre id="output">(.*?)</pre>', markup, re.S).group(1))
print(summary)
assert 'wrong heights = 0, widths with any misplaced visible letter = 0' in summary
PY
```

The script counts Canvas calls before reading the page. It then checks the height and the row of each visible character with a DOM range. This loop uses one UTF-16 unit per character in the English sentence. The emoji and rich text have separate checks.

```text
"Drag the divider to resize this pane.", 16px Arial, 24px line height, 13 segments, 39 calls to measureText
401 widths from 80 to 480px, [width, line count] at transitions = [[80,4],[113,3],[131,2],[252,1]]
layout made 0 calls to measureText and 0 element rectangle reads
At 160px, [line text, width] = [["Drag the divider to ",130.734375],["resize this pane.",116.5078125]]
80px breaks = Drag the |divider to |resize this |pane.
113px breaks = Drag the divider |to resize this |pane.
131px breaks = Drag the divider to |resize this pane.
178px breaks = Drag the divider to resize |this pane.
208px breaks = Drag the divider to resize this |pane.
252px breaks = Drag the divider to resize this pane.
Compared against DOM, wrong heights = 0, widths with any misplaced visible letter = 0
Re-preparing after this → your used 4 calls to measureText
Old handle after clearCache() at 160px = 48px with 0 calls to measureText
Preparing 👩‍💻 read 1 element rectangle(s), measured width = 20, lines at 5px = 1
["A","V"] at 21px, widths plain/rich = 20.15625/21.34375, line counts plain/rich/two native spans = 1/2/1
["ل","ا"] at 10px, widths plain/rich = 8.703125/11.4140625, line counts plain/rich/two native spans = 1/2/1
["A","VATAR"] at 60px, widths plain/rich = 59.265625/60.453125, line counts plain/rich/two native spans = 1/2/1
["Save A","V"] at 61px, widths plain/rich = 60.1875/61.375, line counts plain/rich/two native spans = 1/2/1
```

</details>

<details>
<summary>Repeat the line breaks, glyph counts and caret positions in Rust</summary>

I used Rust 1.100.1 on the same Mac with Xcode installed. Save the first block as `narrow.rs` and run the second block in that folder. The program calls Core Text and Core Foundation directly. It creates one typesetter per string and asks where each line ends at each width. [[5]](#ref-5) [[12]](#ref-12)

```rust
use std::ffi::{c_char, c_void};
use std::ptr;
type Ref = *const c_void;
#[derive(Copy, Clone, Debug)]
#[repr(C)]
struct Range {
    location: isize,
    length: isize,
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithCString(allocator: Ref, s: *const c_char, encoding: u32) -> Ref;
    fn CFAttributedStringCreate(allocator: Ref, string: Ref, attributes: Ref) -> Ref;
    fn CFDictionaryCreate(
        allocator: Ref,
        keys: *const Ref,
        values: *const Ref,
        count: isize,
        keys_cb: Ref,
        vals_cb: Ref,
    ) -> Ref;
    fn CFRelease(r: Ref);
}
#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    static kCTFontAttributeName: Ref;
    fn CTFontCreateWithName(name: Ref, size: f64, matrix: Ref) -> Ref;
    fn CTTypesetterCreateWithAttributedString(string: Ref) -> Ref;
    fn CTTypesetterSuggestLineBreak(typesetter: Ref, start: isize, width: f64) -> isize;
    fn CTTypesetterCreateLine(typesetter: Ref, range: Range) -> Ref;
    fn CTLineGetTypographicBounds(
        line: Ref,
        ascent: *mut f64,
        descent: *mut f64,
        leading: *mut f64,
    ) -> f64;
    fn CTLineGetTrailingWhitespaceWidth(line: Ref) -> f64;
    fn CTLineGetOffsetForStringIndex(line: Ref, index: isize, secondary: *mut f64) -> f64;
    fn CTLineGetGlyphCount(line: Ref) -> isize;
}
fn cfstring(text: &str) -> Ref {
    let c = std::ffi::CString::new(text).unwrap();
    unsafe { CFStringCreateWithCString(ptr::null(), c.as_ptr(), 0x08000100) }
}
fn main() {
    unsafe {
        let nil = ptr::null();
        let name = cfstring("ArialMT");
        let font = CTFontCreateWithName(name, 16.0, nil);
        let attrs = CFDictionaryCreate(nil, &kCTFontAttributeName, &font, 1, nil, nil);
        for text in [
            "Drag the divider to resize this pane.",
            "AVATAR",
            "VATAR",
            "AV",
            "A",
            "V",
            "لا",
            "ل",
            "ا",
            "👩‍💻",
            "Drag אבג 12",
        ] {
            let s = cfstring(text);
            let attributed = CFAttributedStringCreate(nil, s, attrs);
            let typesetter = CTTypesetterCreateWithAttributedString(attributed);
            let len = text.encode_utf16().count() as isize;
            for w in [0.0,0.01,1.0,5.0,10.0,20.0,60.0] {
               println!("{text:?} width {w} -> {}",CTTypesetterSuggestLineBreak(typesetter,0,w))
            }
            let mut last = Vec::new();
            let mut transitions = Vec::new();
            for w in 80..=480 {
                let mut index = 0;
                let mut lines = Vec::new();
                while index < len {
                    let n = CTTypesetterSuggestLineBreak(typesetter, index, w as f64);
                    assert!(n > 0);
                    if w == 160 {
                        let line = CTTypesetterCreateLine(
                            typesetter,
                            Range {
                                location: index,
                                length: n,
                            },
                        );
                        let width = CTLineGetTypographicBounds(
                            line,
                            ptr::null_mut(),
                            ptr::null_mut(),
                            ptr::null_mut(),
                        );
                        let trailing = CTLineGetTrailingWhitespaceWidth(line);
                        let n_glyphs = CTLineGetGlyphCount(line);
                        println!(
                            "{text:?} at 160, {index}..{}: full={width:.6}, minus spaces={:.7}, glyphs={n_glyphs}",
                            index + n,
                            width - trailing
                        );
                        for j in index..index + n {
                            let mut secondary = 0.0;
                            let primary = CTLineGetOffsetForStringIndex(line, j, &mut secondary);
                            if primary != secondary {
                                println!("  caret {j}: {primary:.3}, {secondary:.3}");
                            }
                        }
                        CFRelease(line)
                    }
                    index += n;
                    lines.push(index);
                }
                if lines != last {
                    transitions.push((w, lines.clone()))
                }
                last = lines;
            }
            if transitions.len() > 1 {
                println!("{transitions:?}")
            }
            for r in [typesetter, attributed, s] {
                CFRelease(r)
            }
        }
        for r in [attrs, font, name] {
            CFRelease(r)
        }
    }
}
```

```sh
rustc --edition=2024 narrow.rs
./narrow
```

Each pair below gives the first width in points with that arrangement and the line ends as UTF-16 offsets. At 160 points the first line includes the space after “to”. Subtracting its trailing space gives 130.734375 points, the width Pretext reported in pixels. The results describe this font and system.

```text
"Drag the divider to resize this pane." at 160, 0..20: full=135.179688, minus spaces=130.7343750, glyphs=20
"Drag the divider to resize this pane." at 160, 20..37: full=116.507812, minus spaces=116.5078125, glyphs=17
[(80, [9, 20, 32, 37]), (113, [17, 32, 37]), (131, [20, 37]), (178, [27, 37]), (208, [32, 37]), (252, [37])]
```

</details>

## How much work remains during a drag?

Pretext adds the saved widths until another piece won’t fit. It prepares for words wider than the pane by measuring individual graphemes, the units we read as characters. In Chrome, if their widths don’t add up to the whole word, it can try pairs and then successively longer prefixes. It caps the prefix method at 96 graphemes. [[9]](#ref-9) [[14]](#ref-14)

The [Dynamic Layout demo](https://chenglou.me/pretext/dynamic-layout/) chooses a different width for each line as a logo moves through a column. It passes the end of one line to `layoutNextLine` as the start of the next. The prepared paragraph stays the same. [[15]](#ref-15)

The [chat demo](https://chenglou.me/pretext/markdown-chat/) builds the text of each line only for visible messages. It still recalculates every message’s height when the width changes. In September 2026 the authors tested 100,000 messages in Chrome on an M5 Max. The slowest resize took about 55 ms on the main thread. They made optimizations afterward. I’d time the height calculations separately from drawing the visible rows. [[16]](#ref-16)

## Pros and cons

- Reusing measurements is useful when the same text has to fit many different widths. It also lets a chat view estimate its full height before drawing every line.
- The prepared paragraphs take memory. If the code that counts lines and the code that draws them use different rules, a small difference in spacing can change the height of the entire message.

For our Mac renderer I’d try keeping a Core Text typesetter for each unchanged paragraph. We can ask it where a line ends and draw that exact range with the same typesetter. Two Swift ports of Pretext are useful comparisons for implementing the measurement step. [[5]](#ref-5) [[8]](#ref-8)

## References

<a name="ref-1"></a>**[1] Cheng Lou and contributors.** [Pretext](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/README.md#L23-L45) · [Preparing a paragraph and counting lines](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/src/layout.ts#L126-L167). Version 1.0.0, revision 6ed1edd, November 2026.

<a name="ref-2"></a>**[2] Petar Kirov and Cheng Lou.** [Independent review of Pretext](https://sparkles.petar-kirov.dev/research/text-layout/pretext/) · [Browser line breaking, issue 321](https://github.com/chenglou/pretext/issues/321)

<a name="ref-3"></a>**[3] Pretext contributors.** [Working with line ranges](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/src/layout.ts#L223-L254) · [Creating the line text](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/src/layout.ts#L325-L357)

<a name="ref-4"></a>**[4] Pretext contributors.** [Fonts, bidirectional text and host limitations](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/README.md#L245-L273) · [Host tests](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/src/layout.test.ts#L8093-L8198) · [Space kerning checks](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/src/measurement.ts#L763-L801)

<a name="ref-5"></a>**[5] Apple.** [Core Text Programming Guide, listing 2-5](https://developer.apple.com/library/archive/documentation/StringsTextFonts/Conceptual/CoreText_Programming/LayoutOperations/LayoutOperations.html) · [CTTypesetterSuggestLineBreak](https://developer.apple.com/documentation/coretext/cttypesettersuggestlinebreak%28_%3A_%3A_%3A%29) · [CTLineGetTypographicBounds](https://developer.apple.com/documentation/coretext/ctlinegettypographicbounds%28_%3A_%3A_%3A_%3A%29)

<a name="ref-6"></a>**[6] Pretext contributors.** [Segment metrics](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/src/measurement.ts#L718-L731) · [Font and language state](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/src/measurement.ts#L1362-L1383) · [Clearing the cache](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/src/layout.ts#L360-L372) · [Cache size](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/src/measurement.ts#L456-L467) · [Eviction](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/src/measurement.ts#L615-L621)

<a name="ref-7"></a>**[7] Pretext contributors.** [Markdown chat demo, line heights and scroll anchoring](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/pages/demos/markdown-chat.md#L32-L74)

<a name="ref-8"></a>**[8] webcpu and Tornike Gomareli.** [Swift port, glyph advances and line fallback](https://github.com/webcpu/pretext-swift/blob/3d96e54b3a6e22138bec9fc0c8cb9cbd0478efac/Sources/Pretext/Engine/TextMeasurement.swift#L55-L107) · [Swift PretextKit](https://github.com/tornikegomareli/swift-pretextkit). First implementation at 3d96e54.

<a name="ref-9"></a>**[9] Pretext contributors.** [Checking line breaks against the browser](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/harness/README.md#L25-L42) · [What a recording depends on](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/harness/README.md#L55-L70) · [Counting lines from cached widths](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/src/line-break.ts#L320-L383). The 401-width comparison in section 5 uses the local tests included on this page.

<a name="ref-10"></a>**[10] Pretext contributors.** [How rich text is measured](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/src/rich-inline.ts#L36-L51) · [Kerning across items and limits of segment widths](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/README.md#L245-L251)

<a name="ref-11"></a>**[11] W3C and the Unicode Consortium.** [Shaping across element boundaries](https://www.w3.org/TR/css-text-3/#boundary-shaping) · [Reordering each line](https://www.unicode.org/reports/tr9/#Reordering_Resolved_Levels) · [Shaping and line breaking](https://www.unicode.org/reports/tr9/#Shaping_and_line_breaking)

<a name="ref-12"></a>**[12] Apple.** [Caret positions for one string index](https://developer.apple.com/documentation/coretext/ctlinegetoffsetforstringindex%28_%3A_%3A_%3A%29) · [Line ranges, trailing spaces and hit testing](https://developer.apple.com/documentation/coretext/ctline) · [Creating lines from a paragraph](https://developer.apple.com/documentation/coretext/cttypesetter)

<a name="ref-13"></a>**[13] Pretext contributors.** [When preparation reads the page](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/src/measurement.ts#L1048-L1074) · [Measuring one emoji](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/src/measurement.ts#L1083-L1116) · [Scale and font changes](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/README.md#L263-L266)

<a name="ref-14"></a>**[14] Pretext contributors.** [Break rules for Chrome and Safari](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/src/line-breaks.ts#L1-L33) · [Choosing how to measure a word](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/src/prepare.ts#L515-L525) · [Fitting part of a word](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/src/measurement.ts#L1193-L1238) · [Why stop at 96 graphemes?](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/src/measurement.ts#L439-L444)

<a name="ref-15"></a>**[15] Pretext contributors.** [Dynamic Layout demo](https://chenglou.me/pretext/dynamic-layout/) · [Preparing the body text](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/pages/demos/dynamic-layout.ts#L214-L233) · [Choosing a width and continuing from the previous line](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/pages/demos/dynamic-layout.ts#L269-L349)

<a name="ref-16"></a>**[16] Pretext contributors.** [Markdown Chat measurements](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/pages/demos/markdown-chat.md#L7-L16) · [Heights and visible rows](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/pages/demos/markdown-chat.model.ts#L236-L311) · [Building the visible lines](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/pages/demos/markdown-chat.model.ts#L867-L947) · [Painting styled text](https://github.com/chenglou/pretext/blob/6ed1edd294698374ab2fb0d3eb36276527084879/pages/demos/markdown-chat.ts#L270-L310)
