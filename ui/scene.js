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

const paths = (name, all) => all.map((d) => s("path", { class: name, d }));

/** Sleeps, smokes, or runs over. The hill and the houses hide its foot. */
function volcano(level) {
  const puffs = [[742, 92, 11], [752, 72, 15], [740, 48, 19], [757, 20, 24]].slice(0, level + 1);
  return s("g", { class: `volcano level-${level}` },
    s("circle", { class: "heat", cx: 742, cy: 108, r: 74, fill: "url(#heat)" }),
    s("g", { class: "smoke" }, puffs.map(([cx, cy, r]) => s("g", {},
      s("circle", { cx, cy, r }), s("circle", { class: "smoke-light", cx: cx - r * 0.24, cy: cy - r * 0.22, r: r * 0.66 })))),
    s("path", { class: "cone", d: "M560 292C640 262 690 190 717 110Q742 122 767 110C790 186 850 250 940 292z" }),
    // Its rock: lit from the sun's side, with ridges and gullies down from the top.
    paths("cone-light", ["M717 110C690 190 640 262 560 292H592C640 268 668 236 684 204L680 222L700 176L699 190L722 113z",
      "M728 122L722 158L712 186L716 190L694 236L704 232L676 284H690L722 226L717 222L730 184L727 178L735 120z"]),
    paths("cone-shade", ["M752 114.500Q760 113 767 110C790 186 850 250 940 292H838L812 254L818 250L790 208L795 203L772 164L776 158z",
      "M745 119L750 158L746 164L762 206L757 212L782 262L774 264L786 288H800L790 262L797 258L770 208L775 202L757 160L760 154z"]),
    paths("cone-dark", ["M770 128L784 170L780 176L806 220L800 224L836 272L820 232L826 228L796 178L799 172z",
      "M690 220L676 244L680 248L650 280L664 276L690 244L686 240zM706 150L699 172L702 176L692 196L706 176L703 171z", "M640 262l9-5 6 6-8 5zM668 268l6-5 6 4-5 5zM812 270l8-4 7 6-9 3zM742 236l5-5 6 4-5 6zM716 256l5-4 5 5-6 3z"]),
    s("g", { class: "lava more" },
      s("path", { class: "crust", d: "M738 108C750 140 746 160 752 178C756 192 763 198 760 212C757 222 744 220 743 209C743 197 739 186 739 170C739 150 734 138 730 108zM732 108C727 140 720 152 714 168C710 180 706 184 701 199C697 208 684 203 687 192C692 178 700 170 704 154C708 140 713 130 721 108z" }),
      s("path", { class: "melt", d: "M737 108C747 140 743 160 749 178C753 191 760 199 757 210C755 217 747 216 746 208C746 196 742 186 742 170C742 150 736 138 733 108zM729 108C724 138 717 152 711 166C707 178 703 184 698 197C695 203 688 200 690 193C695 179 703 171 707 156C711 142 716 130 724 108z" }),
      paths("core", ["M738 126C744 146 741 158 746 176", "M748 184C751 193 754 199 752 207", "M722 122C719 138 713 150 709 160", "M705 170C702 180 697 186 695 194"]),
      paths("crust plate", ["M741 160l5 3-1 6-4-2zM750 193l4 1 1 5-4-1zM711 152l4-2 0 5-5 4zM700 178l4 0-2 6-4 0z"])),
    s("g", { class: "lava" },
      s("path", { class: "crust", d: "M719 111Q742 124 765 111C768 124 764 138 758 137C752 135 755 127 750 128C746 129 750 166 741 167C731 166 736 131 732 130C728 129 730 151 724 150C717 149 718 124 719 111z" }),
      s("path", { class: "melt", d: "M722 112Q742 122 762 112C764 122 761 133 757.500 132C754 131 757 123 750 124C744 125 747 161 741 161C735 160 739 127 733 126C727 125 729 145 725 145C721 144 721 122 722 112z" }),
      paths("core", ["M741 122C743 132 739 142 741 153", "M726 119C725 127 726 133 725 139", "M757 117C759 121 758 124 758 127"])),
    s("ellipse", { class: "glow", cx: 742, cy: 110, rx: 25, ry: 7 }));
}

/** `level` says how much there is to clear, from 0 to 3. */
export function scene(level = 0) {
  const [x, y, r] = [884, 133, 54];
  const stop = (offset, name) => s("stop", { offset, class: name });
  return s("svg", { viewBox: "0 0 960 352", preserveAspectRatio: "xMaxYMid slice", class: "scene", "aria-hidden": "true" },
    s("defs", {},
      s("linearGradient", { id: "sky", x1: 0, y1: 0.1, x2: 1, y2: 0.9 }, stop(0, "sky-1"), stop(0.52, "sky-2"), stop(1, "sky-3")),
      s("linearGradient", { id: "sea", x2: 0, y2: 1 }, stop(0, "sea-1"), stop(1, "sea-2")),
      s("radialGradient", { id: "heat" }, stop(0.1, "heat-1"), stop(1, "heat-2"))),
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
