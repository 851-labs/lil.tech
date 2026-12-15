import { searchIndex } from "./search.js";

const $ = (selector) => document.querySelector(selector);
const $$ = (selector) => Array.from(document.querySelectorAll(selector));

function theme(mode) {
  document.documentElement.dataset.mode = mode;
  for (const button of $$("[data-theme]")) {
    button.setAttribute("aria-pressed", String(button.dataset.theme === mode));
  }
}
theme(document.documentElement.dataset.mode || "system");
for (const button of $$("[data-theme]")) {
  button.addEventListener("click", () => {
    theme(button.dataset.theme);
    try {
      localStorage.setItem("lil-theme", button.dataset.theme);
    } catch {
      /* Session only. */
    }
  });
}

// Scroll each sidebar independently. scrollIntoView on a sticky element
// would also scroll the document on initial load and break deep links.
function reveal(container, item) {
  if (!item || !container.clientHeight) return;
  const parent = container.getBoundingClientRect(),
    box = item.getBoundingClientRect();
  if (box.top < parent.top || box.bottom > parent.bottom) {
    container.scrollTop += box.top - parent.top - (parent.height - box.height) / 2;
  }
}

const sidebar = $("#sidebar");
const tree = $(".tree");
function restoreTree() {
  try {
    tree.scrollTop = Number(sessionStorage.getItem("docs-tree"));
  } catch {
    /* Storage disabled. */
  }
  reveal(tree, tree.querySelector("[aria-current]"));
}
restoreTree();
window.addEventListener("pagehide", () => {
  if (!tree.clientHeight) return;
  try {
    sessionStorage.setItem("docs-tree", String(tree.scrollTop));
  } catch {
    /* Storage disabled. */
  }
});

const trigger = $(".mobile [data-menu]");
const mobile = matchMedia("(max-width:790px)");
function drawer(open) {
  document.body.classList.toggle("menu-open", open);
  trigger.setAttribute("aria-expanded", String(open));
  $(".scrim").hidden = !open;
  for (const el of $$(".mobile,main,.skip")) el.inert = open;
  if (open) {
    restoreTree();
    sidebar.querySelector("[data-menu]").focus({ preventScroll: true });
  } else if (mobile.matches) {
    trigger.focus({ preventScroll: true });
  }
}
for (const button of $$("[data-menu]"))
  button.addEventListener("click", () => drawer(!document.body.classList.contains("menu-open")));
$(".scrim").addEventListener("click", () => drawer(false));
mobile.addEventListener("change", () => {
  drawer(false);
  restoreTree();
});
sidebar.addEventListener("click", (event) => {
  if (mobile.matches && event.target.closest("a")) drawer(false);
});
sidebar.addEventListener("keydown", (event) => {
  if (!mobile.matches) return;
  if (event.key === "Escape") drawer(false);
  if (event.key !== "Tab") return;
  const links = sidebar.querySelectorAll("button,a");
  const first = links[0],
    last = links[links.length - 1];
  if ((event.shiftKey && event.target === first) || (!event.shiftKey && event.target === last)) {
    event.preventDefault();
    (event.shiftKey ? last : first).focus();
  }
});

const outline = $(".contents");
const headings = $$(".contents nav a").map((link) => ({
  link,
  h: document.getElementById(link.hash.slice(1)),
}));
let current;
function updateOutline() {
  if (!headings.length || !outline.clientHeight) return;
  const nearBottom = window.scrollY + innerHeight >= document.documentElement.scrollHeight - 2;
  const visibleAnchor = headings.find(
    ({ link, h }) =>
      link.hash === location.hash &&
      h.getBoundingClientRect().top >= 0 &&
      h.getBoundingClientRect().top < innerHeight,
  );
  let active = headings[0];
  if (nearBottom) active = visibleAnchor ?? headings.at(-1);
  else
    for (const entry of headings) {
      if (entry.h.getBoundingClientRect().top > 70) break;
      active = entry;
    }
  if (current === active.link) return;
  current?.removeAttribute("aria-current");
  current = active.link;
  current.setAttribute("aria-current", "location");
  reveal(outline, current);
}
for (const event of ["scroll", "hashchange", "resize", "pageshow"])
  window.addEventListener(event, updateOutline);
new ResizeObserver(updateOutline).observe($("article"));
$(".compact-outline")?.addEventListener("click", (event) => {
  if (event.target.closest("a")) event.currentTarget.open = false;
});

let timer;
function notify(text) {
  clearTimeout(timer);
  $(".notice").textContent = text;
  timer = setTimeout(() => ($(".notice").textContent = ""), 1900);
}
async function fetchPage(path) {
  const response = await fetch(path);
  if (!response.ok) throw new Error("Page unavailable");
  return response.text();
}
for (const button of $$("[data-copy],[data-page],[data-path]")) {
  button.addEventListener("click", async () => {
    try {
      const { path, page } = button.dataset;
      if (page && typeof ClipboardItem !== "undefined") {
        // Safari requires the clipboard call during the click, before fetch resolves.
        const blob = fetchPage(page).then((text) => new Blob([text], { type: "text/plain" }));
        await navigator.clipboard.write([new ClipboardItem({ "text/plain": blob })]);
      } else {
        const text =
          path ??
          (page
            ? await fetchPage(page)
            : button.closest(".code,.sig").querySelector("pre").textContent);
        await navigator.clipboard.writeText(text);
      }
      button.classList.add("copied");
      setTimeout(() => button.classList.remove("copied"), 1700);
      notify(page ? "Markdown copied" : path ? "Path copied" : "Code copied");
    } catch {
      notify("Couldn’t copy. Check clipboard permissions.");
    }
  });
}

const palette = $("#palette"),
  query = $("#query"),
  results = $("#results"),
  summary = $("#summary");
let search, loading, selected;
if (!/Mac|iPhone|iPad/.test(navigator.platform)) $("[data-shortcut]").textContent = "Ctrl K";
function select(option, scroll = true) {
  selected?.setAttribute("aria-selected", "false");
  selected = option;
  if (!selected) {
    query.removeAttribute("aria-activedescendant");
    return;
  }
  selected.setAttribute("aria-selected", "true");
  query.setAttribute("aria-activedescendant", selected.id);
  if (scroll) selected.scrollIntoView({ block: "nearest" });
}
function renderResults() {
  if (!search) return;
  const hits = search(query.value);
  summary.textContent = !query.value.trim()
    ? "Suggested"
    : !hits.length
      ? "No matches. Try a component, crate or method name."
      : "Results";
  results.replaceChildren(
    ...hits.map((hit, i) => {
      const a = document.createElement("a");
      a.href = hit.path;
      a.id = "result-" + i;
      a.role = "option";
      a.tabIndex = -1;
      a.setAttribute("aria-selected", "false");
      const title = document.createElement("span"),
        scope = document.createElement("small");
      title.textContent = hit.title;
      scope.textContent = hit.scope;
      a.append(title, scope);
      return a;
    }),
  );
  results.scrollTop = 0;
  select(results.firstElementChild, false);
}
async function openSearch() {
  if (document.body.classList.contains("menu-open")) drawer(false);
  query.value = "";
  palette.showModal();
  query.focus();
  if (!search) {
    summary.textContent = "Loading documentation…";
    try {
      loading ??= fetchPage("/docs/assets/search.json").then((data) =>
        searchIndex(JSON.parse(data)),
      );
      search = await loading;
    } catch {
      loading = undefined;
      summary.textContent = "Couldn’t load search. Close and reopen to try again.";
      return;
    }
  }
  renderResults();
}
for (const button of $$("[data-search]")) button.addEventListener("click", openSearch);
document.addEventListener("keydown", (event) => {
  if (event.isComposing || event.altKey) return;
  const shortcut = (event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k";
  const slash =
    event.key === "/" &&
    !event.metaKey &&
    !event.ctrlKey &&
    !palette.open &&
    !event.target.matches("input,textarea,[contenteditable]");
  if (!shortcut && !slash) return;
  event.preventDefault();
  if (event.repeat) return;
  if (palette.open) palette.close();
  else void openSearch();
});
palette.addEventListener("click", (event) => {
  if (event.target !== palette) return;
  const box = palette.getBoundingClientRect();
  if (
    event.clientX < box.left ||
    event.clientX > box.right ||
    event.clientY < box.top ||
    event.clientY > box.bottom
  )
    palette.close();
});
query.addEventListener("input", renderResults);
query.addEventListener("keydown", (event) => {
  if (event.isComposing) return;
  if (event.key === "Escape") {
    // A search input can consume Escape to clear its text before the
    // enclosing dialog gets a chance to close.
    event.preventDefault();
    palette.close();
  } else if (event.key === "Enter") {
    event.preventDefault();
    selected?.click();
  } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    select(
      event.key === "ArrowDown"
        ? (selected?.nextElementSibling ?? results.firstElementChild)
        : (selected?.previousElementSibling ?? results.lastElementChild),
    );
  }
});
results.addEventListener("pointermove", (event) => {
  const option = event.target.closest("a");
  if (option && option !== selected && event.pointerType === "mouse") select(option, false);
});
results.addEventListener("click", (event) => {
  if (event.target.closest("a") && !event.metaKey && !event.ctrlKey) palette.close();
});
