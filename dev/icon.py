"""Draws src-tauri/icons/icon.ico: a shelf with room left on it."""

import struct
import zlib
from pathlib import Path

GREEN, PALE, WHITE = (10, 107, 75), (98, 204, 159), (255, 255, 255)
# left, top, right, bottom, corner radius, colour, on a 0-1 canvas
SHAPES = [
    (0.02, 0.02, 0.98, 0.98, 0.20, GREEN),
    (0.20, 0.22, 0.80, 0.36, 0.04, WHITE),
    (0.20, 0.43, 0.80, 0.57, 0.04, WHITE),
    (0.20, 0.64, 0.46, 0.78, 0.04, WHITE),
    (0.53, 0.64, 0.80, 0.78, 0.04, PALE),
]
SAMPLES = 4


def inside(x, y, shape):
    left, top, right, bottom, r, _ = shape
    dx = max(left + r - x, 0, x - (right - r))
    dy = max(top + r - y, 0, y - (bottom - r))
    return left <= x <= right and top <= y <= bottom and dx * dx + dy * dy <= r * r


def pixel(px, py, size):
    total, hits = [0, 0, 0], 0
    for i in range(SAMPLES * SAMPLES):
        x = (px + (i % SAMPLES + 0.5) / SAMPLES) / size
        y = (py + (i // SAMPLES + 0.5) / SAMPLES) / size
        colour = next((s[5] for s in reversed(SHAPES) if inside(x, y, s)), None)
        if colour:
            hits += 1
            total = [a + b for a, b in zip(total, colour)]
    return bytes([*(c // hits for c in total), 255 * hits // SAMPLES**2]) if hits else bytes(4)


def png(size):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    rows = b"".join(b"\0" + b"".join(pixel(x, y, size) for x in range(size)) for y in range(size))
    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")


sizes = [256, 64, 48, 32, 16]
images = [png(s) for s in sizes]
out = struct.pack("<HHH", 0, 1, len(sizes))
offset = 6 + 16 * len(sizes)
for size, image in zip(sizes, images):
    out += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(image), offset)
    offset += len(image)

folder = Path(__file__).resolve().parent.parent / "src-tauri" / "icons"
folder.mkdir(parents=True, exist_ok=True)
(folder / "icon.ico").write_bytes(out + b"".join(images))
