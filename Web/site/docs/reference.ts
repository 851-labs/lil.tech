import { readFileSync, readdirSync } from "node:fs";
import { join, posix } from "node:path";
import { parseHTML } from "linkedom";

export const repository = "https://github.com/851-labs/lil.tech";
export const sourceRoot = `${repository}/blob/main`;

export interface Page {
  path: string;
  title: string;
  kind: string;
  source: string;
  html: string;
}

// Start at the public module indexes. The other files in a rustdoc output
// directory include redirects for private modules and may include old builds.
function route(file: string) {
  const path = file
    .replace(/^lil_/, "lil-")
    .replace(/\/index\.html$/, "")
    .replace(/\/(?:struct|enum|trait|fn|constant|type)\.([\w]+)\.html$/, "/$1");
  if (!/^lil-[\w-]+(?:\/\w+)*$/.test(path)) throw new Error(`Unknown rustdoc path ${file}`);
  return `/docs/api/${path}`;
}

function sourceUrl(file: string) {
  const match = /^src\/(lil_\w+)\/(.+\.rs)\.html(?:#(\d+)(?:-(\d+))?)?$/.exec(file);
  if (!match) throw new Error(`Unknown source link ${file}`);
  const [, lib, path, first, last] = match;
  const lines = first ? `#L${first}${last ? `-L${last}` : ""}` : "";
  return `${sourceRoot}/Rust/engine/${lib!.replace("_", "-")}/src/${path}${lines}`;
}

function methodBlock(method: Element) {
  const name = method.id.split(".")[1]!;
  const signature = method.querySelector(".code-header")!;
  const details = method.closest("details.toggle");
  const notes = details?.querySelector(":scope > .docblock")?.innerHTML ?? "";
  const href = method.querySelector(".src")?.getAttribute("href");
  const link = href
    ? `<a class="source" href="${href}" aria-label="Source for ${name}">Source ↗</a>`
    : "";
  return `<div class="method-heading"><h3 id="${method.id}">${name}</h3>${link}</div>
    <pre class="signature"><code>${signature.innerHTML}</code></pre>${notes}`;
}

function referenceBody(main: Element) {
  const lead = main.querySelector(".top-doc .docblock");
  const declaration = main.querySelector(".item-decl");
  const first = lead?.firstElementChild;
  let body = "";
  if (first?.localName === "p") {
    body += first.outerHTML;
    first.remove();
  }
  if (declaration) {
    declaration.className = "signature";
    body += declaration.outerHTML;
  }
  if (lead) body += lead.innerHTML;
  for (const section of main.querySelectorAll(":scope > h2")) {
    const sibling = section.nextElementSibling;
    if (!sibling) continue;
    const title = section.textContent!.trim();
    const heading = `<h2 id="${section.id}">${title}</h2>`;
    if (sibling.matches("dl.item-table")) {
      body += heading + sibling.outerHTML;
    } else if (section.id === "fields" || section.id === "variants") {
      const fields =
        section.id === "fields"
          ? main.querySelectorAll(".structfield")
          : sibling.querySelectorAll("section.variant");
      body += heading;
      for (const item of fields) {
        const code = item.querySelector("code,.code-header")!;
        const desc = item.nextElementSibling;
        const docs = desc?.matches(".docblock") ? desc.innerHTML : "";
        const props = desc?.matches(".sub-variant") ? desc : desc?.nextElementSibling;
        body += `<h3 class="field" id="${item.id}"><code>${code.innerHTML}</code></h3>${docs}`;
        if (props?.matches(".sub-variant")) body += props.outerHTML;
      }
    } else if (section.id === "implementations" || sibling.matches("div.methods")) {
      const methods = sibling.querySelectorAll(
        "section.method,section.associatedconstant,section.associatedtype",
      );
      if (methods.length) {
        body +=
          section.id === "implementations" ? '<h2 id="implementations">Methods</h2>' : heading;
        body += Array.from(methods, methodBlock).join("");
      }
    } else if (section.id === "trait-implementations") {
      // Keep the actual impls, omitting the generic blanket and auto-trait lists.
      body += heading;
      for (const impl of sibling.querySelectorAll("section.impl .code-header")) {
        body += `<p class="impl"><code>${impl.innerHTML}</code></p>`;
      }
    }
  }
  return body;
}

export function references(root: string, crates: string[]): Page[] {
  const pages: Page[] = [];
  const redirects = new Map<string, string>();
  function destination(path: string) {
    if (!redirects.has(path)) {
      // Intra-doc links sometimes identify a re-export by its private module.
      const html = readFileSync(join(root, path), "utf8");
      const redirect = html.slice(0, 500).match(/http-equiv="refresh" content="0;URL=([^"]+)"/);
      redirects.set(path, redirect ? posix.join(posix.dirname(path), redirect[1]!) : path);
    }
    return redirects.get(path)!;
  }
  const queue = new Set(crates.map((c) => `${c.replace("-", "_")}/index.html`));
  for (const file of queue) {
    const { document } = parseHTML(readFileSync(join(root, file), "utf8"));
    const main = document.querySelector("#main-content")!;
    const heading = main?.querySelector(".main-heading");
    const title = heading?.querySelector("h1 span")?.textContent;
    const kind = heading?.querySelector("h1")?.firstChild?.textContent?.trim();
    if (!title || !kind) throw new Error(`Unexpected rustdoc layout in ${file}`);
    main
      .querySelectorAll(".anchor, .example-wrap .test-arrow, .docblock .example-wrap .tooltip")
      .forEach((n) => n.remove());
    for (const a of main.querySelectorAll("a[href]")) {
      const href = a.getAttribute("href")!;
      if (/^(https?:|#|mailto:)/.test(href)) continue;
      const [path, hash] = href.split("#");
      const target = posix.join(posix.dirname(file), path!);
      if (target.startsWith("src/")) {
        a.setAttribute("href", sourceUrl(target + (hash ? `#${hash}` : "")));
      } else if (/^lil_\w+\//.test(target)) {
        if (a.closest("dl.item-table")) queue.add(destination(target));
        a.setAttribute("href", route(destination(target)) + (hash ? `#${hash}` : ""));
      }
    }
    const source = heading!.querySelector("a.src")?.getAttribute("href");
    const fallback = sourceUrl("src/" + file.split("/")[0] + "/lib.rs.html");
    pages.push({
      path: route(file),
      title: kind === "Crate" ? title.replace("_", "-") : title,
      kind,
      source: source ?? fallback,
      html: referenceBody(main),
    });
  }
  return pages;
}

// Include newly added engine crates automatically. The navigation can still
// put the most commonly used crates first.
export function engineCrates(root: string) {
  return readdirSync(join(root, "engine"), { withFileTypes: true })
    .filter((e) => e.isDirectory() && e.name.startsWith("lil-"))
    .map((e) => e.name)
    .sort();
}
