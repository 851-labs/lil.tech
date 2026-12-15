import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";

const wasm = new URL(
  "../../../Rust/target/site/wasm32-unknown-unknown/release/lil_site_spring.wasm",
  import.meta.url,
);
const module = await WebAssembly.compile(await readFile(wasm));

function spring() {
  return new WebAssembly.Instance(module).exports;
}

test("dragging resets position, target and speed in one instance only", () => {
  const a = spring();
  const b = spring();
  a.set_target(100);
  a.set_velocity(20);
  a.jump(12.5);
  assert.equal(a.step(0.1, 0.5, 0, 0.01), 0);
  assert.equal(a.value(), 12.5);
  assert.equal(a.velocity(), 0);
  assert.equal(b.value(), 0);
});

test("a new target preserves release velocity until the spring turns around", () => {
  const s = spring();
  s.jump(10);
  s.set_velocity(80);
  s.set_target(20);
  assert.equal(s.velocity(), 80);
  assert.equal(s.step(0.05, 0.5, 0, 0.01), 1);
  const x = s.value();
  const v = s.velocity();
  s.set_target(-5);
  assert.equal(s.value(), x);
  assert.equal(s.velocity(), v);
  assert.equal(s.step(0.005, 0.5, 0, 0.01), 1);
  assert.ok(s.value() > x);
  assert.equal(s.step(2, 0.5, 0, 0.01), 0);
  assert.equal(s.value(), -5);
  assert.equal(s.velocity(), 0);
});

test("a half period in seconds gives the expected damping and overshoot", () => {
  function halfway(bounce) {
    const s = spring();
    s.set_target(1);
    assert.equal(s.step(0.25, 0.5, bounce, 0.001), 1);
    return s.value();
  }
  const critical = halfway(0);
  assert.ok(Math.abs(critical - (1 - (1 + Math.PI) * Math.exp(-Math.PI))) < 1e-6);
  assert.ok(halfway(-0.5) < critical);
  assert.ok(halfway(0.5) > 1);
});

test("precision can settle a spring even without elapsed time", () => {
  const s = spring();
  s.set_target(0.125);
  assert.equal(s.step(0, 0.5, 0, 0.01), 1);
  assert.equal(s.value(), 0);
  assert.equal(s.step(0, 0.5, 0, 0.25), 0);
  assert.equal(s.value(), 0.125);
});
