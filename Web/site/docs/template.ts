import { parseHTML } from "linkedom";
import hljs from "highlight.js/lib/core";
import rust from "highlight.js/lib/languages/rust";
import bash from "highlight.js/lib/languages/bash";
import json from "highlight.js/lib/languages/json";
import ini from "highlight.js/lib/languages/ini";
import { repository, type Page } from "./reference.ts";
import { icon } from "./icons.ts";

hljs.registerLanguage("rust", rust);
hljs.registerLanguage("bash", bash);
hljs.registerLanguage("json", json);
hljs.registerLanguage("toml", ini);

const escape = (s: string) =>
  s
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
const compact = (s: string | null | undefined) => (s ?? "").replace(/\s+/g, " ").trim();
type Heading = { id: string; title: string; sub: boolean };
export type SearchEntry = { path: string; title: string; scope: string; text: string };
const isApi = (p: Page) => p.path.startsWith("/docs/api/");

function codePanel(raw: string, language: string) {
  const known = hljs.getLanguage(language);
  const content = known ? hljs.highlight(raw, { language }).value : escape(raw);
  const shell = ["bash", "shell", "sh"].includes(language);
  const label = shell ? "Terminal" : language === "rust" ? "Rust" : language.toUpperCase();
  return `<div class="code"><div class="code-bar"><span>${icon(shell ? "terminal" : "code", 15)}${escape(label)}</span>${copyButton("Copy code")}</div><pre tabindex="0"><code>${content}</code></pre></div>`;
}

function copyButton(label: string) {
  return `<button class="copy icon-button" title="${label}" aria-label="${label}" data-copy>${icon("copy")}${icon("tick")}</button>`;
}

function springDemo() {
  const sample = `use lil_motion::{Spring, SpringParams};

let mut spring = Spring::from_to(0.0, 1.0);
let params = SpringParams::new(0.55, 0.65);

// Advance the spring by the time since the last frame.
let moving = spring.step(1.0 / 60.0, params, 0.001);
let position = spring.value();`;
  return `<figure class="spring" id="spring" aria-label="Interactive example of lil-motion">
  <div class="simulation">
   <div class="track"><canvas aria-hidden="true"></canvas>
   <button class="handle" aria-label="Spring handle. Drag, use the arrow keys or press Space to replay." title="Drag and release"><i></i><i></i><i></i></button>
   </div>
   <div class="demo-tools">
     <span class="hint">${icon("hand", 16)}<span>Drag and release</span></span>
     <button type="button" class="replay">${icon("replay", 15)} Replay</button>
   </div>
  </div>
  <div class="sample" hidden>${codePanel(sample, "rust")}</div>
  <figcaption><a href="/docs/api/lil-motion/Spring">${icon("box", 15)}lil-motion</a>
   <button type="button" class="show-code" aria-expanded="false">${icon("code", 16)}<span>View code</span></button>
  </figcaption>
 </figure>`;
}

function itemScope(p: Page) {
  return isApi(p)
    ? p.path.substring("/docs/api/".length).split("/").slice(0, -1).join(" › ") || "API reference"
    : p.kind;
}

export function prepare(p: Page, index: SearchEntry[]) {
  const { document } = parseHTML(`<!doctype html><html><body>${p.html}</body></html>`);
  const body = document.body;
  const description = compact(body.querySelector("p")?.textContent);
  const headings: Heading[] = [];
  const scope = itemScope(p);
  const label = isApi(p) ? p.path.slice(10).replaceAll("/", "::") : p.title;
  index.push({ path: p.path, title: p.title, scope, text: description });
  body.querySelectorAll("pre").forEach((pre) => {
    if (pre.classList.contains("signature")) {
      pre.setAttribute("tabindex", "0");
      pre.outerHTML = `<div class="sig">${pre.outerHTML}${copyButton("Copy signature")}</div>`;
      return;
    }
    const lang =
      pre.querySelector("code")?.className.replace("language-", "") ||
      (pre.classList.contains("rust") ? "rust" : "text");
    pre.outerHTML = codePanel((pre.textContent ?? "").trimEnd(), lang);
  });
  for (const h of body.querySelectorAll("h2,h3")) {
    const text = compact(h.textContent);
    h.id ||= text
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-|-$/g, "");
    const title = h.classList.contains("field") ? h.id.split(".")[1]! : text;
    headings.push({ id: h.id, title, sub: h.tagName === "H3" });
    let next = h.closest(".method-heading")?.nextElementSibling ?? h.nextElementSibling;
    if (next?.matches(".sig")) next = next.nextElementSibling;
    const intro = compact(next?.matches("p") ? next.textContent : "");
    const name =
      h.id.startsWith("method.") || h.id.startsWith("tymethod.") ? `${p.title}::${title}` : title;
    index.push({ path: `${p.path}#${h.id}`, title: name, scope: label, text: intro });
    h.insertAdjacentHTML(
      "beforeend",
      `<a href="#${h.id}" class="anchor" aria-label="Link to ${escape(title)}">${icon("link", 18)}</a>`,
    );
  }
  body.querySelectorAll("table").forEach((t) => {
    t.outerHTML = `<div class="table-scroll" tabindex="0">${t.outerHTML}</div>`;
  });
  const hasSpring = p.html.includes("<!-- spring -->");
  if (hasSpring) body.innerHTML = body.innerHTML.replace("<!-- spring -->", springDemo());
  const ids = Array.from(body.querySelectorAll("[id]"), (el) => el.id);
  if (ids.length !== new Set(ids).size) throw new Error(`Duplicate heading in ${p.path}`);
  return {
    ...p,
    html: body.innerHTML,
    description,
    headings,
    hasSpring,
    ids: new Set(["top", ...ids]),
    links: Array.from(body.querySelectorAll("a[href]"), (el) => el.getAttribute("href")!),
  };
}

type Prepared = ReturnType<typeof prepare>;
function navTree(page: Page, nav: Page[]) {
  const groups = Map.groupBy(nav, (item) => item.kind);
  let sections = "";
  for (const [group, pages] of groups) {
    const links = pages.map((p) => {
      const current =
        page.path === p.path
          ? ' aria-current="page"'
          : page.path.startsWith(p.path + "/") && isApi(p)
            ? ' aria-current="location"'
            : "";
      return `<a href="${p.path}"${current}>${escape(p.title)}</a>`;
    });
    sections += `<section><h2>${group === "Crate" ? "API reference" : group}</h2>${links.join("")}</section>`;
  }
  return sections;
}

function toc(page: Prepared, compact = false) {
  const title = page.headings.length ? "On this page" : page.kind;
  const links = page.headings.map(
    (h) => `<a href="#${h.id}"${h.sub ? ' class="sub"' : ""}>${escape(h.title)}</a>`,
  );
  const tag = compact ? "summary" : "h2";
  return `<${tag}>${icon("toc")}${title}</${tag}>${links.length ? `<nav aria-label="On this page">${links.join("")}</nav>` : ""}
 <div class="resources"><a href="${page.source}">${isApi(page) ? icon("code") : icon("pencil")}${isApi(page) ? "View source" : "Edit on GitHub"} ${icon("diagonal", 13)}</a>
 ${isApi(page) ? "" : `<a href="${page.path}/page.md">${icon("text")}View Markdown</a>`}</div>`;
}

function breadcrumbs(page: Page) {
  if (!isApi(page)) return "";
  const crumbs = page.path.slice(10).split("/");
  crumbs.pop();
  return `<div class="breadcrumb">${crumbs.map((part, i) => `<a href="/docs/api/${crumbs.slice(0, i + 1).join("/")}">${part}</a>${icon("right", 13)}`).join("")}${page.kind}</div>`;
}

function adjacent(page: Page, nav: Page[]) {
  const i = nav.findIndex((p) => p.path === page.path);
  const back = i === -1 ? nav.find((p) => page.path.startsWith(p.path + "/")) : nav[i - 1];
  const next = i === -1 ? undefined : nav[i + 1];
  return `<nav class="adjacent" aria-label="More documentation">
 ${back ? `<a href="${back.path}">${icon("arrow", 17)}${escape(back.title)}</a>` : ""}
 ${next ? `<a href="${next.path}" rel="next">${escape(next.title)}${icon("arrow", 17)}</a>` : ""}</nav>`;
}

function pageAction(page: Page) {
  return `<button class="page-copy" data-${isApi(page) ? "path" : "page"}="${isApi(page) ? page.path.slice(10).replace("-", "_").replaceAll("/", "::") : page.path + "/page.md"}">${icon("copy", 15)}${icon("tick", 15)}<span>Copy ${isApi(page) ? "path" : "page"}</span></button>`;
}

function search() {
  return `<dialog aria-labelledby="search-title" id="palette">
   <form method="dialog"><label for="query" id="search-title">${icon("search", 21)}<span class="sr">Search documentation</span></label>
     <input autofocus id="query" type="search" placeholder="Search documentation…" autocomplete="off" spellcheck="false" role="combobox" aria-controls="results" aria-expanded="true" aria-autocomplete="list"/>
     <button value="cancel" aria-label="Close search"><kbd>Esc</kbd></button></form>
   <div id="summary" role="status"></div>
   <div id="results" role="listbox" aria-label="Search results"></div>
   <footer><span><kbd>↑</kbd><kbd>↓</kbd> Navigate</span><span><kbd>↵</kbd> Open</span></footer>
 </dialog>`;
}
function logo() {
  return `<a class="brand" href="/docs" aria-label="lil docs home">
    <svg width="34" height="32" viewBox="0 0 34 32" fill="currentColor" aria-hidden="true">
      <rect x="1" y="1" width="8" height="30" rx="4"/><rect x="13" y="12" width="8" height="19" rx="4"/><circle cx="17" cy="5.25" r="4.25" fill="var(--accent)"/><rect x="25" y="1" width="8" height="30" rx="4"/>
    </svg><i></i>Docs</a>`;
}

export function render(page: Prepared, nav: Page[]) {
  const theme = (
    [
      ["light", "sun"],
      ["system", "monitor"],
      ["dark", "moon"],
    ] as const
  )
    .map(
      ([mode, symbol]) =>
        `<button data-theme="${mode}" title="${mode[0]!.toUpperCase() + mode.slice(1)} theme" aria-label="${mode} theme">${icon(symbol)}</button>`,
    )
    .join("");
  const title = escape(page.title);
  return `<!doctype html>
<html lang="en"><head>
 <meta charset="utf-8"/>
 <meta name="viewport" content="width=device-width, initial-scale=1"/>
 <title>${title}${isApi(page) ? " · " + itemScope(page) : ""} · lil docs</title>
 <meta name="description" content="${escape(page.description)}"/>
 <link rel="canonical" href="https://lil.tech${page.path}"/>
 <link rel="icon" href="/docs/assets/mark.svg"/>
 <link rel="preload" as="font" type="font/woff2" crossorigin href="/docs/assets/geist.woff2"/>
 <script>try{document.documentElement.dataset.mode=localStorage.getItem("lil-theme")||"system"}catch{}</script>
 <link rel="stylesheet" href="/docs/assets/docs.css"/>
 <script type="module" src="/docs/assets/docs.js"></script>
 ${page.hasSpring ? '<script type="module" src="/docs/assets/spring.js"></script>' : ""}
</head>
<body id="top">
 <a class="skip" href="#main">Skip to content</a>
 <header class="mobile"><button aria-label="Open navigation" aria-expanded="false" aria-controls="sidebar" data-menu>${icon("menu", 21)}</button>${logo()}<button data-search aria-label="Search documentation">${icon("search", 20)}</button></header>
 <div class="layout">
 <div class="scrim" hidden></div>
 <aside id="sidebar" aria-label="Documentation">
   <div class="rail-top"><div class="identity">${logo()}<button aria-label="Close navigation" data-menu>${icon("close", 20)}</button></div>
   <button data-search class="launcher" aria-keyshortcuts="Meta+k Control+k">${icon("search", 17)}Search docs<kbd data-shortcut>⌘ K</kbd></button></div>
   <nav class="tree" aria-label="Documentation pages">${navTree(page, nav)}</nav>
   <div class="rail-foot"><a href="${repository}">${icon("github", 17)} GitHub ${icon("diagonal", 12)}</a><div class="theme" role="group" aria-label="Appearance">${theme}</div></div>
 </aside>
 <main tabindex="-1" id="main">
   ${breadcrumbs(page)}
   <div class="title"><h1>${title}</h1>${pageAction(page)}</div>
   <details class="compact-outline">${toc(page, true)}</details>
   <article class="${isApi(page) ? "reference" : "guide"}">${page.html}</article>
   ${adjacent(page, nav)}
 </main>
 <aside class="contents" aria-label="Page outline">${toc(page)}</aside>
 </div>
 ${search()}<div class="notice" role="status"></div>
</body></html>`;
}
