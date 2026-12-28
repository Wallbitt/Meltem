// The volcano erupts once something was cleared: lava runs down the whole window, says what's gone, and drains away.
// It only plays over the result, which is there from the start for screen readers and for whoever clicks it away.

import { h } from "./dom.js";
import { size, t } from "./i18n.js";
import { mayMove, get, read, write } from "./settings.js";

// Milliseconds from the start
const BURSTS = 700;
const LAVA = 1800;
const COVERED = 2700;
const DRAINS = 4400;
const OVER = 5200;

// From the glowing front to the lava behind it: how far each layer is behind the first, and its colour.
const LAYERS = [[0, "#ffd166"], [0.05, "#ff8f1f"], [0.11, "#e8480f"], [0.2, "#a5210b"]];
const WORDS = ["smoke", "ash", "pressure", "score"];

const clamp = (n) => Math.min(1, Math.max(0, n));
/** How far `now` is between two moments, from 0 to 1. */
const between = (now, from, to) => clamp((now - from) / (to - from));
/** Starts and stops softly. */
const easing = (n) => n * n * (3 - 2 * n);
const slowing = (n) => 1 - (1 - n) ** 3;
const random = (from, to) => from + Math.random() * (to - from);

/** Another sentence than the last time. */
function nextWords(freed) {
  const last = read("eruption", null);
  const others = WORDS.filter((name) => name !== last);
  const name = others[Math.floor(Math.random() * others.length)];
  write("eruption", name);
  return t(`eruption.${name}`, { size: size(freed) });
}

/** Whether it may play: not with less movement, and high contrast shows no pictures at all. */
const mayErupt = () => mayMove() && get("theme") !== "contrast" && !matchMedia("(forced-colors: active)").matches;

/** Drips of different widths and lengths, across the whole window. */
function drips(width, height, long) {
  const all = [];
  for (let x = random(-40, 0); x < width; x += all.at(-1).w) all.push({ x, w: random(44, 120), long: random(0.15, 1) * long * height });
  return all;
}

/** The lower edge of the lava, from left to right. `y` is where the gaps between the drips are. */
function edge(pen, all, y) {
  for (const { x, w, long } of all) {
    const [thick, gap] = [w * 0.3, w * 0.2];
    pen.lineTo(x, y + long);
    pen.arc(x + thick, y + long, thick, Math.PI, 0, true);
    pen.lineTo(x + 2 * thick, y + gap);
    pen.arc(x + 2 * thick + gap, y + gap, gap, Math.PI, 0);
  }
}

export function erupt(freed) {
  if (!mayErupt()) return;
  const canvas = h("canvas", {});
  const all = h("div", { className: "eruption", "aria-hidden": "true" }, canvas, h("p", {}, h("span", {}, nextWords(freed))));
  document.body.append(all);
  const pen = canvas.getContext("2d");
  const { clientWidth: width, clientHeight: height } = all;
  const sharp = Math.min(2, devicePixelRatio);
  canvas.width = width * sharp;
  canvas.height = height * sharp;
  pen.scale(sharp, sharp);

  const scale = Math.min(width, height * 1.4) / 900;
  const crater = [width / 2, height * 0.52];
  const curtains = LAYERS.map(() => drips(width, height, 0.24));
  const folds = [[0.62, "#b52a0d"], [0.3, "#c8390f"]].map(([at, color]) => ({ at, color, all: drips(width, height, 0.3) }));
  const longest = height * 0.24 + 60;
  const bombs = Array.from({ length: 70 }, () => ({
    at: BURSTS + random(0, 1) ** 1.6 * 1500, x: random(-0.4, 0.4) * scale, y: random(-1.15, -0.5) * scale, r: random(4, 15) * scale, color: LAYERS[Math.floor(random(0, 3))][1],
  }));
  const smoke = Array.from({ length: 16 }, (_, i) => ({ at: 250 + i * 110, x: random(-0.16, 0.16) * scale, r: random(35, 85) * scale }));

  function mountain(now) {
    const up = easing(between(now, 0, BURSTS + 150));
    const [x, top] = [crater[0], crater[1] + (1 - up) * height * 0.5];
    const wide = Math.max(width * 0.42, 260 * scale);
    const mouth = 62 * scale;
    for (const { at, x: aside, r } of smoke) {
      if (now <= at) continue;
      // Quick out of the crater, then slower and slower.
      const age = 1.6 * slowing(between(now, at, at + 3200));
      pen.fillStyle = `rgb(74 58 84 / ${0.75 * clamp(age * 4)})`;
      pen.beginPath();
      pen.arc(x + aside * age * 900, top - age * 330 * scale, r * (0.5 + age), 0, 2 * Math.PI);
      pen.fill();
    }
    pen.fillStyle = "#ff8f1f";
    pen.beginPath();
    pen.ellipse(x, top + 4 * scale, mouth, 16 * scale, 0, 0, 2 * Math.PI);
    pen.fill();
    pen.fillStyle = "#33213d";
    pen.beginPath();
    pen.moveTo(x - mouth, top);
    pen.quadraticCurveTo(x - mouth * 2.4, height * 0.84, x - wide, height + 40);
    pen.lineTo(x + wide, height + 40);
    pen.quadraticCurveTo(x + mouth * 2.4, height * 0.84, x + mouth, top);
    pen.quadraticCurveTo(x, top + 26 * scale, x - mouth, top);
    pen.fill();
    // Lava runs down its sides, each stream at its own pace, and slower on the way.
    const drop = height - top;
    pen.lineCap = pen.lineJoin = "round";
    pen.strokeStyle = "#ff7a1a";
    for (const [start, end, far, thick, from, takes] of [[-0.6, -2.4, 0.8, 16, 250, 1900], [0.05, 0.5, 1, 22, 0, 1800], [0.62, 2.6, 0.62, 13, 450, 1700]]) {
      const down = far * (1 - (1 - between(now, BURSTS + from, BURSTS + from + takes)) ** 1.8);
      if (!down) continue;
      pen.lineWidth = thick * scale;
      pen.beginPath();
      for (let step = 0; step <= 50; step++) {
        const part = (down * step) / 50;
        pen.lineTo(x + (start + (end - start) * part ** 1.5) * mouth + Math.sin(part * 13 + start * 9) * 15 * scale * part ** 0.5, top + 14 * scale + part * drop);
      }
      pen.stroke();
    }
    for (const bomb of bombs) {
      const age = now - bomb.at;
      if (age <= 0) continue;
      pen.fillStyle = bomb.color;
      pen.beginPath();
      pen.arc(x + bomb.x * age, top + bomb.y * age + 0.0008 * scale * age * age, bomb.r, 0, 2 * Math.PI);
      pen.fill();
    }
  }

  function lava(now) {
    const reach = height + longest;
    const slack = 1 + LAYERS.at(-1)[0];
    // It speeds up like something that falls.
    const fallen = between(now, LAVA, COVERED) ** 1.6;
    const drained = between(now, DRAINS, OVER) ** 1.6;
    LAYERS.forEach(([behind, color], i) => {
      const front = (fallen * slack - behind) * reach - longest;
      if (front <= -longest) return;
      // What came last leaves last.
      const back = drained ? (drained * slack - LAYERS.at(-1 - i)[0]) * reach - 20 : -longest;
      const top = (x) => Math.min(front, back + Math.sin(x / 90 + i) * 16);
      pen.fillStyle = color;
      pen.beginPath();
      pen.moveTo(0, top(0));
      edge(pen, curtains[i], front);
      for (let x = width; x >= 0; x -= width / 40) pen.lineTo(x, top(x));
      pen.fill();
    });
    // While it covers everything, brighter lava keeps flowing over it.
    const flow = between(now, COVERED - 150, DRAINS);
    if (!flow) return;
    pen.save();
    // Only where the last layer is, which was drawn just now.
    pen.clip();
    for (const { at, color, all } of folds) {
      pen.fillStyle = color;
      pen.beginPath();
      pen.moveTo(0, -20);
      edge(pen, all, (slowing(flow) * at * 1.15 - 0.35) * height);
      pen.lineTo(width, -20);
      pen.fill();
    }
    pen.restore();
  }

  let started = null;
  let ended = false;
  function end() {
    ended = true;
    removeEventListener("keydown", end);
    removeEventListener("resize", end);
    all.remove();
  }
  function draw(time) {
    if (ended) return;
    if (started === null) {
      // The words go by the same clock. In a minimised window nothing is drawn until somebody comes back.
      started = time;
      all.classList.add("erupts");
    }
    const now = time - started;
    if (now >= OVER) return end();
    pen.clearRect(0, 0, width, height);
    if (now < COVERED + 200) {
      pen.fillStyle = `rgb(28 12 34 / ${0.72 * between(now, 0, 300)})`;
      pen.fillRect(0, 0, width, height);
      // It trembles more and more until it bursts, and then calms down.
      const shakes = 5 * scale * (now < BURSTS ? between(now, 0, BURSTS) ** 2 : 1 - easing(between(now, BURSTS, BURSTS + 1000)));
      pen.save();
      pen.translate(Math.sin(now / 34) * shakes, Math.cos(now / 27) * shakes * 0.6);
      mountain(now);
      pen.restore();
    }
    lava(now);
    requestAnimationFrame(draw);
  }
  // Whoever has seen it before doesn't have to wait.
  all.addEventListener("pointerdown", end);
  addEventListener("keydown", end);
  addEventListener("resize", end);
  requestAnimationFrame(draw);
}
