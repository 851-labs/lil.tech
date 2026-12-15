// Render the guides and Rust API into the same static site. Only the small
// search index and the live spring need requests after the page loads.
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { marked } from "marked";
import { engineCrates, references, sourceRoot, type Page } from "./reference.ts";
import { prepare, render, type SearchEntry } from "./template.ts";

const home = fileURLToPath(new URL("..", import.meta.url));
const rust = resolve(home, "../../Rust");
const author = resolve(home, "../../docs/site");
const target = resolve(rust, "target/site");
const out = resolve(home, "dist");
const mac = "aarch64-apple-darwin";
const wasm = "wasm32-unknown-unknown";
const crates = engineCrates(rust);

function cargo(command: string, ...args: string[]) {
  execFileSync("cargo", [command, "--offline", "--locked", "--target-dir", target, ...args], {
    cwd: rust,
    stdio: "inherit",
    env: { ...process.env, DOCS_RS: "1" },
  });
}

// Dependencies must finish documenting before rustdoc resolves links on
// re-exports such as lil_scene::Rect. Only engine crates become site pages.
cargo("doc", "--all-features", "--target", mac, ...crates.flatMap((c) => ["-p", c]));
cargo("build", "--release", "--manifest-path", join(home, "spring/Cargo.toml"), "--target", wasm);

const chapters = [
  ["Getting started", ["", "first-app", "architecture", "examples"]],
  [
    "Guides",
    ["layout", "drawing", "motion", "input", "macos", "headless", "agents"].map(
      (file) => `guides/${file}`,
    ),
  ],
  [
    "Components",
    [
      "button",
      "switch",
      "segmented-control",
      "context-menu",
      "custom",
      "text-field",
      "search",
      "editor",
      "symbols",
      "colors",
      "typography",
      "glass",
      "window",
    ].map((file) => `components/${file}`),
  ],
] as const;
const pages: Page[] = [];
const markdown = new Map<string, string>();
for (const [kind, files] of chapters) {
  for (const name of files) {
    const file = `${name || "index"}.md`;
    const text = readFileSync(join(author, file), "utf8").trim();
    const title = text.match(/^# (.+)\n/)?.[1];
    if (!title) throw new Error(`Missing title in ${file}`);
    const path = name ? `/docs/${name}` : "/docs";
    const html = marked.parse(text.slice(text.indexOf("\n")).trim(), { async: false });
    pages.push({ path, title, html, kind, source: `${sourceRoot}/docs/site/${file}` });
    markdown.set(
      path,
      text
        .replace(
          "<!-- spring -->",
          "[Try the spring in your browser](https://lil.tech/docs#spring)",
        )
        .replaceAll("](/docs", "](https://lil.tech/docs"),
    );
  }
}
const api = references(join(target, mac, "doc"), crates);
const order = [
  "lil-ui",
  "lil-actions",
  "lil-arrange",
  "lil-geometry",
  "lil-input",
  "lil-motion",
  "lil-scene",
  "lil-macos",
];
const modules = api
  .filter((p) => p.kind === "Crate")
  .sort((a, b) => order.indexOf(a.title) - order.indexOf(b.title));
if (modules.length !== crates.length) throw new Error("Every crate needs an index page");
const nav = [...pages, ...modules];
const index: SearchEntry[] = [];
const prepared = [...pages, ...api].map((p) => prepare(p, index));
const paths = new Map(prepared.map((p) => [p.path, p]));
if (paths.size !== prepared.length) throw new Error("Duplicate page path");
for (const page of prepared) {
  for (const link of page.links) {
    if (!link.startsWith("/docs") && !link.startsWith("#")) continue;
    const [path, hash] = link.split("#");
    const next = paths.get(path || page.path);
    if (!next || (hash && !next.ids.has(hash)))
      throw new Error(`${page.path} links to missing ${link}`);
  }
}

rmSync(out, { recursive: true, force: true });
cpSync(join(home, "public"), out, { recursive: true });
const assets = join(out, "docs/assets");
cpSync(join(home, "docs/assets"), assets, { recursive: true });
for (const face of ["geist", "geist-mono"]) {
  const dir = join(home, "node_modules/@fontsource-variable", face);
  cpSync(join(dir, `files/${face}-latin-wght-normal.woff2`), join(assets, face + ".woff2"));
  cpSync(join(dir, "LICENSE"), join(assets, face + "-license.txt"));
}
cpSync(join(target, wasm, "release/lil_site_spring.wasm"), join(assets, "spring.wasm"));
for (const page of prepared) {
  const dir = join(out, page.path);
  mkdirSync(resolve(dir, ".."), { recursive: true });
  writeFileSync(dir + ".html", render(page, nav));
  const md = markdown.get(page.path);
  if (md) {
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, "page.md"), md + "\n");
  }
}
writeFileSync(join(assets, "search.json"), JSON.stringify(index));
const lines = nav.map(
  (p) => `- [${p.title}](https://lil.tech${p.path}${markdown.has(p.path) ? "/page.md" : ""})`,
);
writeFileSync(
  join(out, "llms.txt"),
  [
    "# lil",
    "",
    "> A Rust UI engine with a native macOS host and a headless runtime.",
    "",
    ...lines,
    "",
  ].join("\n"),
);
console.log(
  `Built ${pages.length} guides and ${api.length} Rust API pages. Indexed ${index.length} entries.`,
);
