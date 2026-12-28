// The volcano erupts once something was cleared: lava runs down the whole window, says what's gone, and drains away.
// It only plays over the result, which is there from the start for screen readers and for whoever clicks it away.

import { h } from "./dom.js";
import { size, t } from "./i18n.js";
import { mayMove, get, read, write } from "./settings.js";

// Milliseconds from the start
const LAVA = 900;
const COVERED = 1800;
const DRAINS = 3500;
const OVER = 4300;

// From the glowing front to the lava behind it: how far each layer is behind the first, and its colour.
const LAYERS = [[0, "#ffc94f", "#fff0b8"], [0.05, "#ff8f1f", "#ffc163"], [0.11, "#e8480f", "#ff8a3d"], [0.2, "#a5210b"]];
const WORDS = ["smoke", "ash", "pressure", "score"];

const clamp = (n) => Math.min(1, Math.max(0, n));
/** How far `now` is between two moments, from 0 to 1. */
const between = (now, from, to) => clamp((now - from) / (to - from));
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

const hex = (color) => [1, 3, 5].map((at) => parseInt(color.slice(at, at + 2), 16));
/** The colours of lava from cooled to white-hot, in 256 steps. */
const HEAT = (() => {
  const all = [[0, "#24090c"], [0.3, "#4d120d"], [0.48, "#9c210b"], [0.66, "#e8480f"], [0.84, "#ff9a26"], [1, "#ffe9a6"]].map(([at, color]) => [at, hex(color)]);
  return Array.from({ length: 256 }, (_, i) => {
    const next = Math.max(1, all.findIndex(([at]) => at >= i / 255));
    const [[from, a], [to, b]] = [all[next - 1], all[next]];
    return a.map((n, k) => n + ((b[k] - n) * (i / 255 - from)) / (to - from));
  });
})();

const NUMBERS = Float32Array.from({ length: 4096 }, Math.random);
/** A number from 0 to 1 that's always the same for the same place. */
const chance = (x, y, seed) => NUMBERS[(x * 73 + y * 1181 + seed * 397) & 4095];
/** The same, but flowing softly from one place to the next. */
function cloud(x, y, seed) {
  const [i, j] = [Math.floor(x), Math.floor(y)];
  const u = (x - i) ** 2 * (3 - 2 * (x - i));
  const v = (y - j) ** 2 * (3 - 2 * (y - j));
  const above = chance(i, j, seed) * (1 - u) + chance(i + 1, j, seed) * u;
  const below = chance(i, j + 1, seed) * (1 - u) + chance(i + 1, j + 1, seed) * u;
  return above * (1 - v) + below * v;
}

/** Lava that starts to cool: dark plates of crust with glowing cracks between them. Drawn once, small, and stretched. */
function crusted(width, height, plate) {
  const small = Math.min(1, Math.sqrt(130_000 / (width * height)));
  const canvas = h("canvas", { width: Math.ceil(width * small), height: Math.ceil(height * small) });
  const pen = canvas.getContext("2d");
  const image = pen.createImageData(canvas.width, canvas.height);
  const seed = Math.floor(Math.random() * 50);
  const step = 1 / (small * plate);
  for (let py = 0, at = 0; py < canvas.height; py++) {
    for (let px = 0; px < canvas.width; px++, at += 4) {
      const [x0, y0] = [px * step, py * step * 1.25];
      const x = x0 + (cloud(x0 * 1.7, y0 * 1.7, seed) - 0.5) * 0.9 + (cloud(x0 * 5, y0 * 5, seed) - 0.5) * 0.22;
      const y = y0 + (cloud(x0 * 1.7, y0 * 1.7, seed + 9) - 0.5) * 0.9 + (cloud(x0 * 5, y0 * 5, seed + 9) - 0.5) * 0.22;
      // How far it is to the middle of the nearest two plates. The crack is where both are as far.
      let [first, second] = [9, 9];
      const [i, j] = [Math.floor(x), Math.floor(y)];
      for (let cj = j - 1; cj <= j + 1; cj++) {
        for (let ci = i - 1; ci <= i + 1; ci++) {
          const [aside, along] = [ci + chance(ci, cj, seed) - x, cj + chance(ci, cj, seed + 3) - y];
          const far = Math.sqrt(aside * aside + along * along);
          if (far < first) [first, second] = [far, first];
          else if (far < second) second = far;
        }
      }
      const hot = cloud(x0 * 0.45, y0 * 0.45, seed + 5);
      const crack = 1 - clamp((second - first) / (0.1 + 0.42 * hot * hot));
      const rough = cloud(x0 * 9, y0 * 9, seed) * 0.16 + cloud(x0 * 2.5, y0 * 2.5, seed + 7) * 0.2;
      const color = HEAT[Math.round(255 * clamp(rough + crack ** 1.5 * (0.6 + 0.4 * hot)))];
      image.data.set(color, at);
      image.data[at + 3] = 255;
    }
  }
  pen.putImageData(image, 0, 0);
  return canvas;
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
  const crust = crusted(width, height * 1.15, 150 * scale);
  const longest = height * 0.24 + 60;
  const bombs = Array.from({ length: 70 }, () => ({
    at: random(250, 1500), x: random(-0.5, 0.5) * scale, y: random(-1.35, -0.6) * scale, r: random(4, 15) * scale, color: LAYERS[Math.floor(random(0, 3))][1],
  }));
  const smoke = Array.from({ length: 16 }, (_, i) => ({ at: 120 + i * 70, x: random(-0.16, 0.16) * scale, r: random(35, 85) * scale }));

  const ridges = Array.from({ length: 13 }, (_, i) => ({ from: (i - 6) / 6.5, turn: random(-0.3, 0.3), thick: random(9, 30), color: ["#40294a", "#281a31", "#4c3152"][i % 3] }));

  function mountain(now) {
    const up = slowing(between(now, 0, 380));
    const [x, top] = [crater[0], crater[1] + (1 - up) * height * 0.5];
    const wide = Math.max(width * 0.42, 260 * scale);
    const mouth = 62 * scale;
    for (const { at, x: aside, r } of smoke) {
      const age = (now - at) / 1000;
      if (age <= 0) continue;
      pen.fillStyle = `rgb(74 58 84 / ${0.75 * clamp(age * 4)})`;
      pen.beginPath();
      const [sx, sy, big] = [x + aside * age * 900, top - age * 330 * scale, r * (0.5 + age)];
      pen.arc(sx, sy, big, 0, 2 * Math.PI);
      pen.fill();
      pen.fillStyle = `rgb(120 92 116 / ${0.4 * clamp(age * 4)})`;
      pen.beginPath();
      pen.arc(sx - big * 0.2, sy - big * 0.2, big * 0.68, 0, 2 * Math.PI);
      pen.fill();
    }
    const light = pen.createRadialGradient(x, top, 0, x, top, 330 * scale);
    light.addColorStop(0, "rgb(255 170 70 / 0.8)");
    light.addColorStop(1, "rgb(255 110 30 / 0)");
    pen.fillStyle = light;
    pen.fillRect(0, 0, width, height);
    pen.fillStyle = "#ffd166";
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
    // Rock: ridges that fan out from the top, lit by the fire.
    pen.save();
    pen.clip();
    for (const { from, turn, thick, color } of ridges) {
      pen.fillStyle = color;
      pen.beginPath();
      const at = (part, side) => [x + mouth * (from + (from * 3.2 + turn) * part ** 1.4) + side * thick * part * scale + Math.sin(part * 31 + from * 40) * 9 * part * scale, top + part * (height - top)];
      for (let part = 0; part <= 1; part += 0.05) pen.lineTo(...at(part, -1));
      for (let part = 1; part >= 0; part -= 0.1) pen.lineTo(...at(part, 1));
      pen.fill();
    }
    pen.fillStyle = light;
    pen.globalAlpha = 0.55;
    pen.fillRect(0, 0, width, height);
    pen.restore();
    // Lava runs down its sides.
    const down = between(now, 250, 1100);
    const drop = height - top;
    pen.lineCap = pen.lineJoin = "round";
    for (const [color, part, dashed] of [["#8f1f0c", 1.45], ["#ff6a1f", 1], ["#ffd166", 0.34, true]]) for (const [start, end, far, thick] of [[-0.6, -2.4, 0.8, 16], [0.05, 0.5, 1, 22], [0.62, 2.6, 0.62, 13]]) {
      pen.strokeStyle = color;
      pen.lineWidth = thick * scale * part;
      pen.setLineDash(dashed ? [60 * scale, 26 * scale] : []);
      pen.lineDashOffset = -now * 0.12 * scale;
      pen.beginPath();
      for (let way = 0; way <= down * far; way += 0.02) {
        pen.lineTo(x + (start + (end - start) * way ** 1.5) * mouth + Math.sin(way * 13 + start * 9) * 15 * scale * way ** 0.5, top + 14 * scale + way * drop);
      }
      pen.stroke();
    }
    pen.setLineDash([]);
    for (const bomb of bombs) {
      const age = now - bomb.at;
      if (age <= 0) continue;
      pen.fillStyle = bomb.color;
      pen.beginPath();
      pen.arc(x + bomb.x * age, top + bomb.y * age + 0.0011 * scale * age * age, bomb.r, 0, 2 * Math.PI);
      pen.fill();
      pen.fillStyle = "#fff0b8";
      pen.beginPath();
      pen.arc(x + bomb.x * age - bomb.r * 0.2, top + bomb.y * age + 0.0011 * scale * age * age - bomb.r * 0.2, bomb.r * 0.42, 0, 2 * Math.PI);
      pen.fill();
    }
  }

  function lava(now) {
    const reach = height + longest;
    const slack = 1 + LAYERS.at(-1)[0];
    // It speeds up like something that falls.
    const fallen = between(now, LAVA, COVERED) ** 1.6;
    const drained = between(now, DRAINS, OVER) ** 1.6;
    LAYERS.forEach(([behind, color, shine], i) => {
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
      if (!shine || drained) return;
      // Wet and round: light on one side of each drip.
      pen.strokeStyle = shine;
      pen.beginPath();
      for (const { x, w, long } of curtains[i]) {
        const thick = w * 0.3;
        pen.moveTo(x + thick * 0.5, front + long - Math.min(long * 0.6, thick * 2.6));
        pen.lineTo(x + thick * 0.5, front + long - thick * 0.1);
        pen.arc(x + thick, front + long, thick * 0.5, Math.PI, Math.PI * 0.72, true);
      }
      pen.lineWidth = 7 * scale;
      pen.stroke();
    });
    // Behind the glowing front it cools: the last layer gets its crust.
    const last = (fallen * slack - LAYERS.at(-1)[0]) * reach - longest;
    if (last <= -longest) return;
    pen.save();
    pen.clip();
    pen.drawImage(crust, 0, -0.15 * height * (1 - between(now, LAVA, OVER)), width, height * 1.15);
    const molten = pen.createLinearGradient(0, last - height * 0.3, 0, last + longest * 0.5);
    molten.addColorStop(0, "rgb(200 50 12 / 0)");
    molten.addColorStop(1, "rgb(200 50 12 / 1)");
    pen.fillStyle = molten;
    pen.fillRect(0, 0, width, height);
    // Darker in the middle, so the words are easy to read.
    const middle = pen.createRadialGradient(0, 0, 0, 0, 0, 1);
    middle.addColorStop(0, "rgb(36 9 12 / 0.82)");
    middle.addColorStop(0.55, "rgb(36 9 12 / 0.6)");
    middle.addColorStop(1, "rgb(36 9 12 / 0)");
    pen.translate(width / 2, height / 2);
    pen.scale(Math.min(width * 0.55, 560), Math.min(height * 0.4, 240));
    pen.fillStyle = middle;
    pen.fillRect(-1, -1, 2, 2);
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
    started ??= time;
    const now = time - started;
    if (now >= OVER) return end();
    pen.clearRect(0, 0, width, height);
    if (now < COVERED + 200) {
      pen.fillStyle = `rgb(28 12 34 / ${0.72 * between(now, 0, 300)})`;
      pen.fillRect(0, 0, width, height);
        const shakes = 5 * scale * (1 - between(now, 250, 1100));
      pen.save();
      pen.translate(Math.sin(now / 21) * shakes, Math.cos(now / 17) * shakes);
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
