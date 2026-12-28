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

const CONE = "M560 292C640 262 690 190 717 110Q742 122 767 110C790 186 850 250 940 292z";
const stream = (thick, d) => s("path", { d, pathLength: 1, "stroke-width": thick });

/** Sleeps, smokes, or runs over. The hill and the houses hide its foot. */
function volcano(level) {
  return s("g", { class: `volcano level-${level}` },
    s("g", { class: "smoke" }, [[742, 92, 11], [752, 72, 15], [740, 48, 19], [757, 20, 24]].slice(0, level + 1).map(([cx, cy, r]) => s("circle", { cx, cy, r }))),
    s("ellipse", { class: "glow", cx: 742, cy: 110, rx: 25, ry: 7 }),
    s("path", { class: "cone", d: CONE }),
    s("path", { class: "cone-shade", d: "M752 115.1Q759.5 113.7 767 110C790 186 850 250 940 292H850C800 230 768 170 752 115.1z" }),
    // Each stream of lava finds its own way down from the rim, see style.css. Only on the cone, not above it.
    s("clipPath", { id: "cone" }, s("path", { d: CONE })),
    s("g", { class: "lava", "clip-path": "url(#cone)" },
      stream(9, "M742 118Q729 118 718 111"),
      stream(9, "M742 118Q755 118 766 111"),
      stream(12, "M740 104C742 124 740 138 741 154"),
      stream(9, "M727 104C728 120 726 130 726 140"),
      stream(10, "M758 104C758 116 759 122 758 129"),
      s("g", { class: "more" },
        stream(12, "M740 104C746 148 751 176 751 208"),
        stream(11, "M724 104C719 146 706 170 695 196"))));
}

/** `level` says how much there is to clear, from 0 to 3. */
export function scene(level = 0) {
  const [x, y, r] = [884, 133, 54];
  const stop = (offset, name) => s("stop", { offset, class: name });
  return s("svg", { viewBox: "0 0 960 352", preserveAspectRatio: "xMaxYMid slice", class: "scene", "aria-hidden": "true" },
    s("defs", {},
      s("linearGradient", { id: "sky", x1: 0, y1: 0.1, x2: 1, y2: 0.9 }, stop(0, "sky-1"), stop(0.52, "sky-2"), stop(1, "sky-3")),
      s("linearGradient", { id: "sea", x2: 0, y2: 1 }, stop(0, "sea-1"), stop(1, "sea-2"))),
    s("rect", { width: 960, height: 352, fill: "url(#sky)" }),
    s("rect", { y: 286, width: 960, height: 66, fill: "url(#sea)" }),
    s("g", { class: "wind" }, ["M580 150H662a15 15 0 1 0-15-15", "M562 176H646a13 13 0 1 1-13 13", "M560 204H606", "M790 60H862a12 12 0 1 0-12-12"].map((d) => s("path", { d, pathLength: 100 }))),
    s("path", { class: "waves", d: "M60 318h54M220 334h80M420 316h46M500 336h70M690 334h60M850 330h50" }),
    s("g", { class: "island" },
      s("circle", { class: "sun", cx: 640, cy: 88, r: 27 }),
      s("path", { class: "far", d: "M400 286C470 260 520 266 570 250S660 262 720 286z" }),
      volcano(level),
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
