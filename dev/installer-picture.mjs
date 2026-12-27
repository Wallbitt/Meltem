// Draws src-tauri/installer/side.bmp from the island in ui/scene.js, for the installer's first and last page.
// Needs Playwright (npm install playwright) and `node dev/serve.mjs` running.

import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const { chromium } = createRequire(import.meta.url)("playwright");
// Twice the size Windows shows at 100%, so it stays sharp on bigger screens.
const [width, height] = [328, 628];

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width, height }, colorScheme: "light" });
await page.goto("http://127.0.0.1:5178/ui/");
const pixels = await page.evaluate(async ([width, height]) => {
  const { scene } = await import("/ui/scene.js");
  const picture = scene();
  // The part with the windmill.
  picture.setAttribute("viewBox", "776 0 184 352");
  picture.setAttribute("style", "position: static; width: 100vw; height: 100vh; display: block");
  document.body.replaceChildren(picture);
  // Colours come from the style sheet, so they're written into the picture before it's drawn.
  for (const el of picture.querySelectorAll("*")) {
    const style = getComputedStyle(el);
    for (const name of ["fill", "stroke", "stroke-width", "stroke-linecap", "opacity", "stop-color"]) el.style.setProperty(name, style.getPropertyValue(name));
  }
  const image = new Image();
  const copy = picture.cloneNode(true);
  copy.setAttribute("xmlns", "http://www.w3.org/2000/svg");
  copy.setAttribute("style", "");
  copy.setAttribute("width", width);
  copy.setAttribute("height", height);
  image.src = `data:image/svg+xml,${encodeURIComponent(copy.outerHTML)}`;
  await image.decode();
  const canvas = new OffscreenCanvas(width, height).getContext("2d");
  canvas.drawImage(image, 0, 0, width, height);
  return [...canvas.getImageData(0, 0, width, height).data];
}, [width, height]);
await browser.close();

// A plain 24-bit bitmap: rows from the bottom up, each blue, green, red.
const row = Math.ceil((width * 3) / 4) * 4;
const out = Buffer.alloc(54 + row * height);
out.write("BM");
out.writeUInt32LE(out.length, 2);
out.writeUInt32LE(54, 10);
out.writeUInt32LE(40, 14);
out.writeInt32LE(width, 18);
out.writeInt32LE(height, 22);
out.writeUInt16LE(1, 26);
out.writeUInt16LE(24, 28);
for (let y = 0; y < height; y++) {
  for (let x = 0; x < width; x++) {
    const from = ((height - 1 - y) * width + x) * 4;
    out.set([pixels[from + 2], pixels[from + 1], pixels[from]], 54 + y * row + x * 3);
  }
}
writeFileSync(fileURLToPath(new URL("../src-tauri/installer/side.bmp", import.meta.url)), out);
