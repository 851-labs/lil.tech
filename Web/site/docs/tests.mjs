import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { parseHTML } from "linkedom";
import { searchIndex } from "./assets/search.js";

const out = fileURLToPath(new URL("../dist", import.meta.url));
const rust = fileURLToPath(new URL("../../../Rust", import.meta.url));
const read = (path) => readFileSync(join(out, path), "utf8");
const entries = JSON.parse(read("docs/assets/search.json"));
const pages = entries.filter((e) => !e.path.includes("#"));

test("all authored pages are in the sidebar and the search index", () => {
  const directory = fileURLToPath(new URL("../../../docs/site", import.meta.url));
  const { document } = parseHTML(read("docs.html"));
  const links = new Set(
    Array.from(document.querySelectorAll(".tree a"), (a) => a.getAttribute("href")),
  );
  for (const name of readdirSync(directory, { recursive: true }).filter((n) => n.endsWith(".md"))) {
    const path = name === "index.md" ? "/docs" : "/docs/" + name.slice(0, -3);
    assert.ok(links.has(path), path);
    assert.ok(
      entries.some((e) => e.path === path),
      path,
    );
    assert.match(read(path + "/page.md"), /^# /);
  }
  for (const path of [
    "index.html",
    "agents/index.html",
    "privacy/index.html",
    "404.html",
    "llms.txt",
  ]) {
    assert.ok(read(path).length > 0);
  }
});

test("all page and section matches resolve to an actual heading", () => {
  const hashes = Map.groupBy(
    entries.filter((e) => e.path.includes("#")),
    (e) => e.path.split("#")[0],
  );
  for (const { path, title } of pages) {
    const { document } = parseHTML(read(path + ".html"));
    assert.equal(document.querySelector("h1")?.textContent, title, path);
    for (const entry of hashes.get(path) ?? []) {
      const id = entry.path.split("#")[1];
      assert.ok(document.getElementById(id), entry.path);
    }
  }
});

test("re-exported types keep links to their definitions and method sources", () => {
  const geometry = "/Rust/engine/lil-geometry/src/lib.rs#L";
  for (const name of ["arrange", "input", "scene", "ui"]) {
    const path = `docs/api/lil-${name}/Rect.html`;
    const { document } = parseHTML(read(path));
    const source = document.querySelector(".resources a")?.getAttribute("href");
    assert.ok(source?.includes(geometry), path);
    const methods = document.querySelectorAll(".method-heading");
    assert.ok(methods.length > 0, path);
    for (const method of methods) {
      const link = method.querySelector("a.source")?.getAttribute("href");
      assert.ok(link?.includes(geometry), `${path}#${method.querySelector("h3").id}`);
    }
    assert.ok(document.querySelector('a[href="/docs/api/lil-geometry/Axis"]'), path);
  }
});

test("identifiers, natural language and pasteable Rust paths reach the right page", () => {
  const search = searchIndex(entries);
  for (const [term, path] of [
    ["context menu", "/docs/components/context-menu"],
    ["context_menu", "/docs/api/lil-ui/Ui#method.context_menu"],
    ["lil_ui::Ui::system_switch", "/docs/api/lil-ui/Ui#method.system_switch"],
    ["SpringParams", "/docs/api/lil-motion/SpringParams"],
    ["lil_ui::Ui", "/docs/api/lil-ui/Ui"],
    ["Spring::set_target", "/docs/api/lil-motion/Spring#method.set_target"],
    ["MenuItem::submenu", "/docs/api/lil-ui/MenuItem#method.submenu"],
    ["SF Symbols", "/docs/components/symbols"],
  ])
    assert.equal(search(term)[0]?.path, path, term);
  assert.deepEqual(
    search("set_target", 2)
      .map((e) => e.title)
      .sort((a, b) => a.localeCompare(b)),
    ["Animations::set_target", "Spring::set_target"],
  );
  assert.deepEqual(search("no_such_method_82"), []);
  assert.ok(search("").length);
});

// Compile the actual published fragments, one module per snippet. Nothing
// runs an app, opens a window or writes to the clipboard during this check.
test("the Rust examples on every guide compile independently", () => {
  const target = join(rust, "target", "site");
  const examples = join(target, "guide-examples");
  mkdirSync(examples, { recursive: true });
  const modules = ["#![allow(dead_code)]"];
  for (const { path } of pages) {
    if (path.startsWith("/docs/api/")) continue;
    const guide = read(path + "/page.md");
    let i = 0;
    for (const [, source] of guide.matchAll(/```rust\n([\s\S]*?)\n```/g)) {
      const name = path.slice(1).replaceAll(/[^a-z0-9]/g, "_") + "_" + ++i;
      modules.push(`#[path = "${name}.rs"] mod ${name};`);
      writeFileSync(join(examples, name + ".rs"), source + "\n");
    }
    if (path.startsWith("/docs/components/")) assert.ok(i > 0, path);
  }
  writeFileSync(join(examples, "lib.rs"), modules.join("\n"));
  writeFileSync(
    join(examples, "Cargo.toml"),
    `[workspace]
[package]
name = "lil-guide-examples"
version = "0.0.0"
edition = "2024"
publish = false

[lib]
path = "lib.rs"

[dependencies]
lil-ui = { path = "../../../engine/lil-ui", default-features = false }

[features]
native = ["lil-ui/native"]
`,
  );
  for (const features of [[], ["--features", "native", "--target", "aarch64-apple-darwin"]]) {
    execFileSync(
      "cargo",
      [
        "check",
        "--offline",
        "--quiet",
        "--target-dir",
        target,
        "--manifest-path",
        join(examples, "Cargo.toml"),
        ...features,
      ],
      {
        cwd: rust,
        stdio: "inherit",
        env: { ...process.env, DOCS_RS: "1" },
      },
    );
  }
});
