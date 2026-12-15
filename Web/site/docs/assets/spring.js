// The example runs lil-motion itself. Pixels, hit testing and drawing live
// here. The spring uses a unit displacement so resizing preserves velocity.
const demo = document.querySelector("#spring");
const track = demo.querySelector(".track");
const canvas = track.querySelector("canvas");
const ctx = canvas.getContext("2d");
const knob = demo.querySelector(".handle");
const replay = demo.querySelector(".replay");
const reduce = matchMedia("(prefers-reduced-motion: reduce)");
const code = demo.querySelector(".show-code");
const sample = demo.querySelector(".sample");
const simulation = demo.querySelector(".simulation");
code.addEventListener("click", () => {
  simulation.hidden = !simulation.hidden;
  sample.hidden = !simulation.hidden;
  code.ariaExpanded = String(!sample.hidden);
  code.querySelector("span").textContent = sample.hidden ? "View code" : "Show preview";
});

let spring;
let frame, previous;
let pointer;
let width = 0,
  height = 0,
  start = 0,
  travel = 0;
let position = 1;
function resize() {
  if (!track.clientWidth) return;
  width = track.clientWidth;
  height = track.clientHeight;
  const dpr = Math.min(3, Math.max(1, devicePixelRatio));
  canvas.width = Math.round(width * dpr);
  canvas.height = Math.round(height * dpr);
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  start = width * 0.28 + knob.offsetWidth * 0.5;
  travel = Math.max(24, width * 0.705 - start);
  paint(position);
}

function metal(x1, y1, x2, y2, colors) {
  const fill = ctx.createLinearGradient(x1, y1, x2, y2);
  colors.forEach(([t, color]) => fill.addColorStop(t, color));
  return fill;
}

function mount(x, y, r) {
  ctx.save();
  ctx.translate(x, y);
  ctx.fillStyle = metal(-9, 0, 9, 0, [
    [0, "#878789"],
    [0.16, "#e6e6e6"],
    [0.55, "#d7d7d6"],
    [1, "#868685"],
  ]);
  ctx.shadowColor = "#18181824";
  ctx.shadowBlur = 6;
  ctx.shadowOffsetY = 4;
  ctx.beginPath();
  ctx.roundRect(-9, -r - 14, 18, 2 * r + 28, 8);
  ctx.fill();
  ctx.shadowColor = "transparent";
  ctx.fillStyle = metal(0, -r - 14, 0, r + 14, [
    [0, "#fafafa"],
    [0.45, "#e7e7e7"],
    [1, "#c1c1c2"],
  ]);
  ctx.beginPath();
  ctx.roundRect(-8, -r - 14, 13, 2 * r + 27, 7);
  ctx.fill();
  ctx.strokeStyle = "#55555542";
  ctx.lineWidth = 0.65;
  ctx.stroke();
  for (const cy of [-r - 4, r + 4]) {
    ctx.beginPath();
    ctx.arc(-1, cy, 3.25, 0, Math.PI * 2);
    ctx.fillStyle = metal(0, cy - 3, 0, cy + 3, [
      [0, "#606062"],
      [0.4, "#bbbbbc"],
      [1, "#fdfdfd"],
    ]);
    ctx.fill();
    ctx.stroke();
    ctx.lineWidth = 1.1;
    ctx.strokeStyle = "#777";
    ctx.beginPath();
    ctx.moveTo(-2.3, cy + 1.3);
    ctx.lineTo(0.3, cy - 1.3);
    ctx.stroke();
  }
  ctx.restore();
}

// Paint the far arcs first. Highlights follow the helix as the pitch changes.
function paint(value) {
  const y = height / 2;
  const left = Math.round(width * 0.23);
  const r = Math.min(37, width * 0.074);
  const x = start + travel * value;
  const end = x - knob.offsetWidth * 0.36;
  const loops = width < 430 ? 7 : 10;
  const pitch = (end - left - 33) / loops;
  const depth = r * 0.4;
  const gauge = Math.min(8.5, r * 0.255);
  ctx.clearRect(0, 0, width, height);
  const a = left + 16;
  const b = end - 15;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  const near = metal(0, y - r - 4, 0, y + r + 4, [
    [0, "#5e5e60"],
    [0.085, "#e9e9e9"],
    [0.22, "#9b9b9e"],
    [0.38, "#e6e6e7"],
    [0.51, "#8e8d8c"],
    [0.66, "#5d5c5a"],
    [0.8, "#bdbcbb"],
    [0.93, "#eee"],
    [1, "#8a8987"],
  ]);
  const far = metal(0, y - r, 0, y + r, [
    [0, "#adadaf"],
    [0.12, "#484747"],
    [0.46, "#8a8988"],
    [0.68, "#555452"],
    [0.9, "#323232"],
    [1, "#929190"],
  ]);
  const glint = metal(0, y - r, 0, y + r, [
    [0, "#ffffff99"],
    [0.28, "#fff7"],
    [0.72, "#fff3"],
    [1, "#fff9"],
  ]);
  function wire(path, front) {
    ctx.lineWidth = gauge + 1.2;
    ctx.strokeStyle = front ? "#5c5c5a" : "#504f4d";
    ctx.stroke(path);
    ctx.lineWidth = gauge;
    ctx.strokeStyle = front ? near : far;
    ctx.stroke(path);
    ctx.save();
    ctx.translate(-gauge * 0.24, -gauge * 0.25);
    ctx.lineWidth = gauge * 0.24;
    ctx.strokeStyle = front ? glint : "#ffffff35";
    ctx.stroke(path);
    ctx.restore();
  }
  const shadow = ctx.createRadialGradient(
    (left + end) / 2,
    0,
    0,
    (left + end) / 2,
    0,
    (end - left) / 2 + 15,
  );
  shadow.addColorStop(0, "#20181125");
  shadow.addColorStop(1, "transparent");
  ctx.save();
  ctx.translate(0, y + r + 15);
  ctx.scale(1, 24 / (end - left + 32));
  ctx.fillStyle = shadow;
  ctx.fillRect(left - 15, -width, end - left + 30, width * 2);
  ctx.restore();
  const tail = new Path2D();
  tail.moveTo(left, y);
  tail.lineTo(a - 6, y);
  tail.bezierCurveTo(a + 4, y, a - depth, y - r, a, y - r);
  tail.moveTo(b, y - r);
  tail.bezierCurveTo(b + depth, y - r, b - 4, y, b + 10, y);
  tail.lineTo(x, y);
  wire(tail, true);
  for (const front of [false, true]) {
    for (let i = 0; i < loops; i++) {
      const l = a + i * pitch;
      const path = new Path2D();
      const half = front ? 0 : 1;
      for (let k = 0; k <= 38; k++) {
        const t = k / 38 + half;
        const px = l + pitch * t * 0.5 + depth * Math.sin(t * Math.PI);
        const py = y - r * Math.cos(t * Math.PI);
        if (k === 0) path.moveTo(px, py);
        else path.lineTo(px, py);
      }
      wire(path, front);
    }
  }
  mount(left, y, r);
  knob.style.setProperty("--position", x + "px");
}

function bounds(v) {
  return Math.min((width - knob.offsetWidth * 0.5 - 9 - start) / travel, Math.max(0, v));
}
function display(value) {
  position = bounds(value);
  paint(position);
}
function advance(now) {
  const dt = Math.max(0, (now - previous) / 1000);
  previous = now;
  const moving = spring.step(dt, 0.55, 0.65, 0.001);
  const value = spring.value();
  if (bounds(value) !== value) {
    spring.jump(bounds(value));
    spring.set_target(1);
  }
  display(value);
  frame = moving && !document.hidden ? requestAnimationFrame(advance) : 0;
}
function settle(velocity = 0) {
  cancelAnimationFrame(frame);
  if (reduce.matches) {
    spring.jump(1);
    display(1);
    return;
  }
  spring.set_velocity(velocity);
  spring.set_target(1);
  previous = performance.now();
  frame = requestAnimationFrame(advance);
}
function move(value) {
  cancelAnimationFrame(frame);
  spring.jump(bounds(value));
  display(spring.value());
}
function release(event) {
  if (pointer?.id !== event.pointerId) return;
  const speed = event.type === "pointerup" && event.timeStamp - pointer.t < 80 ? pointer.speed : 0;
  pointer = null;
  settle(Math.max(-4, Math.min(4, speed)));
}
function replaySpring() {
  if (pointer) return;
  move(0);
  settle();
}
function wireEvents() {
  knob.addEventListener("pointerdown", (event) => {
    if (!event.isPrimary || event.button !== 0) return;
    move(position);
    knob.setPointerCapture(event.pointerId);
    pointer = {
      id: event.pointerId,
      start: position,
      x: event.clientX,
      t: event.timeStamp,
      speed: 0,
    };
  });
  knob.addEventListener("pointermove", (event) => {
    if (pointer?.id !== event.pointerId) return;
    const old = position;
    move(pointer.start + (event.clientX - pointer.x) / travel);
    const dt = event.timeStamp - pointer.t;
    if (dt > 0) pointer.speed = ((position - old) * 1000) / dt;
    pointer.t = event.timeStamp;
  });
  for (const type of ["pointerup", "pointercancel", "lostpointercapture"])
    knob.addEventListener(type, release);
  knob.addEventListener("keydown", (event) => {
    if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
      event.preventDefault();
      move(position + (event.key === "ArrowRight" ? 0.16 : -0.16));
      settle();
    }
  });
  knob.addEventListener("click", (e) => {
    if (!e.detail) replaySpring();
  });
  replay.addEventListener("click", replaySpring);
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden && !pointer && position !== 1) settle(spring.velocity());
  });
}
new ResizeObserver(resize).observe(track);
resize();
try {
  const response = await fetch("/docs/assets/spring.wasm");
  if (!response.ok) throw new Error("Missing spring");
  const { instance } = await WebAssembly.instantiate(await response.arrayBuffer());
  spring = instance.exports;
  spring.jump(1);
  wireEvents();
} catch {
  demo.querySelector(".hint span").textContent = "Static preview";
  replay.hidden = true;
  knob.disabled = true;
}
