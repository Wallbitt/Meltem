"""Draws src-tauri/icons/icon.ico: the wheel of a windmill. ui/scene.js draws the same shape."""

import math
import struct
import zlib
from pathlib import Path

TOP, BOTTOM, WHITE, PALE, HUB = (47, 134, 224), (13, 74, 159), (255, 255, 255), (191, 224, 255), (13, 74, 159)
SIZE, CORNER, CENTRE, HUB_SIZE = 64, 15, 32, 3.6
# One sail, pointing up from the centre: a straight edge, then curves with two handles each.
CURVES = [((32, 8.5), (40, 9), (46, 13.5), (47.5, 19.5)), ((47.5, 19.5), (41, 20), (35.5, 24.5), (32, 32))]
SAMPLES = 4


def curve(points, t):
    weights = ((1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t**3)
    return tuple(sum(w * p[axis] for w, p in zip(weights, points)) - CENTRE for axis in (0, 1))


SAIL = [(0.0, 0.0)] + [curve(c, i / 16) for c in CURVES for i in range(16)]


def in_sail(x, y):
    hit = False
    for (ax, ay), (bx, by) in zip(SAIL, SAIL[1:] + SAIL[:1]):
        if (ay > y) != (by > y) and x < (bx - ax) * (y - ay) / (by - ay) + ax:
            hit = not hit
    return hit


def colour(x, y):
    """The colour at a point, or None outside the rounded square."""
    dx, dy = max(CORNER - x, 0, x - (SIZE - CORNER)), max(CORNER - y, 0, y - (SIZE - CORNER))
    if dx * dx + dy * dy > CORNER * CORNER:
        return None
    x, y = x - CENTRE, y - CENTRE
    if math.hypot(x, y) <= HUB_SIZE:
        return HUB
    # The sails repeat every 60 degrees, so turn the point back to the first one.
    turn = math.atan2(x, -y) % math.tau
    sail = int(turn // (math.tau / 6)) % 6
    angle, far = turn - sail * math.tau / 6, math.hypot(x, y)
    if in_sail(far * math.sin(angle), -far * math.cos(angle)):
        return PALE if sail % 2 else WHITE
    down = (x + y + SIZE) / (2 * SIZE)
    return tuple(a + (b - a) * down for a, b in zip(TOP, BOTTOM))


def pixel(px, py, size):
    points = [(i + 0.5) / SAMPLES for i in range(SAMPLES)]
    found = [c for a in points for b in points if (c := colour((px + a) * SIZE / size, (py + b) * SIZE / size))]
    if not found:
        return bytes(4)
    return bytes([*(round(sum(c[i] for c in found) / len(found)) for i in range(3)), 255 * len(found) // SAMPLES**2])


def png(size):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    rows = b"".join(b"\0" + b"".join(pixel(x, y, size) for x in range(size)) for y in range(size))
    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")


sizes = [256, 64, 48, 40, 32, 24, 20, 16]
images = [png(s) for s in sizes]
out = struct.pack("<HHH", 0, 1, len(sizes))
offset = 6 + 16 * len(sizes)
for size, image in zip(sizes, images):
    out += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(image), offset)
    offset += len(image)

folder = Path(__file__).resolve().parent.parent / "src-tauri" / "icons"
folder.mkdir(parents=True, exist_ok=True)
(folder / "icon.ico").write_bytes(out + b"".join(images))
