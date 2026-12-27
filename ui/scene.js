// The drawings: the app's icon and the island at the top of Overview.
// Their colours come from style.css, so they follow the theme.

import { s } from "./dom.js";

const spokes = (n, draw) => Array.from({ length: n }, (_, i) => draw(i, (i * 360) / n));

/** The windmill's wheel. dev/icon.py draws the same shape for Windows. */
export function logo() {
  return s("svg", { viewBox: "0 0 64 64", class: "logo", "aria-hidden": "true" },
    s("rect", { class: "logo-back", width: 64, height: 64, rx: 15 }),
    s("g", { class: "logo-wheel" }, spokes(6, (i, turn) =>
      s("path", { class: i % 2 ? "sail pale" : "sail", d: "M32 32V8.5C40 9 46 13.5 47.5 19.500C41 20 35.5 24.5 32 32Z", transform: `rotate(${turn} 32 32)` }))),
    s("circle", { class: "logo-hub", cx: 32, cy: 32, r: 3.6 }));
}

function house(x, y, w, tall, dome) {
  return [
    s("path", { class: "wall", d: `M${x} ${y}h${w}v${tall}h${-w}z` }),
    s("path", { class: "shade", d: `M${x + w * 0.68} ${y}h${w * 0.32}v${tall}h${-w * 0.32}z` }),
    dome ? s("path", { class: "roof", d: `M${x + w * 0.12} ${y}a${w * 0.38} ${w * 0.4} 0 0 1 ${w * 0.76} 0z` }) : [],
    s("rect", { class: "door", x: x + w * 0.26, y: y + tall * 0.45, width: 7, height: 11, rx: 3 }),
  ];
}

// left, top, width, height, dome
const HOUSES = [[668, 252, 44, 42], [716, 226, 54, 62, true], [700, 268, 52, 32], [818, 214, 46, 58], [764, 264, 58, 36], [826, 254, 46, 44], [912, 196, 60, 44], [880, 232, 50, 58], [934, 236, 40, 60]];

export function scene() {
  const [x, y, r] = [884, 133, 54];
  const stop = (offset, name) => s("stop", { offset, class: name });
  return s("svg", { viewBox: "0 0 960 352", preserveAspectRatio: "xMaxYMid slice", class: "scene", "aria-hidden": "true" },
    s("defs", {},
      s("linearGradient", { id: "sky", x1: 0, y1: 0.1, x2: 1, y2: 0.9 }, stop(0, "sky-1"), stop(0.52, "sky-2"), stop(1, "sky-3")),
      s("linearGradient", { id: "sea", x2: 0, y2: 1 }, stop(0, "sea-1"), stop(1, "sea-2"))),
    s("rect", { width: 960, height: 352, fill: "url(#sky)" }),
    s("rect", { y: 286, width: 960, height: 66, fill: "url(#sea)" }),
    s("g", { class: "wind" }, ["M590 150H720a15 15 0 1 0-15-15", "M570 176H770a13 13 0 1 1-13 13", "M620 202H700", "M700 60H800a12 12 0 1 0-12-12"].map((d) => s("path", { d, pathLength: 100 }))),
    s("path", { class: "waves", d: "M60 318h54M220 334h80M420 316h46M500 336h70M690 334h60M850 330h50" }),
    s("g", { class: "island" },
      s("circle", { class: "sun", cx: 640, cy: 88, r: 27 }),
      s("path", { class: "far", d: "M400 286C470 260 520 266 570 250S660 262 720 286z" }),
      s("path", { class: "hill", d: "M585 286C640 262 690 244 744 224C800 204 850 196 900 176C930 164 945 160 960 158V300H620C605 300 592 294 585 286z" }),
      HOUSES.map((at) => house(...at)),
      s("path", { class: "wall", d: "M856 218L864 140H904L912 218z" }),
      s("path", { class: "shade", d: "M891 140h13l8 78h-16z" }),
      s("path", { class: "roof", d: "M858 141L884 106L910 141z" }),
      s("rect", { class: "door", x: 877, y: 194, width: 11, height: 20, rx: 5 }),
      s("g", { class: "wheel" }, spokes(8, (_, turn) => s("g", { transform: `rotate(${turn + 14} ${x} ${y})` },
        s("path", { class: "spoke", d: `M${x} ${y}V${y - r}` }),
        s("path", { class: "canvas", d: `M${x + 1} ${y - r + 1}L${x + r * 0.3} ${y - r * 0.86}L${x + 1} ${y - r * 0.34}z` })))),
      s("circle", { class: "hub", cx: x, cy: y, r: 4 }),
      s("path", { class: "shore", d: "M560 306C640 296 780 298 960 296V318C820 314 680 318 560 306z" })));
}
