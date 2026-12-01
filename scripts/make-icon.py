#!/usr/bin/env python3
"""Draws the icon of the gallery (a weave of four threads over four) and writes it in the forms
the systems want, into gallery/assets/icon/:

  weft-1024.png   the picture, for the web and for anything that wants a PNG
  weft-256.png    for a Linux desktop entry
  weft.ico        16, 32, 48 and 256 px, for Windows
  weft.icns       128 to 1024 px, for macOS

It uses nothing outside the Python standard library, and draws each size itself rather than
scaling one down, so the edges are as clean at 16 px as at 1024. Run it again only to change
the drawing: the files are kept in the repository so a build needs no Python.
"""
import math
import os
import struct
import zlib

INK = (0x14, 0x16, 0x1B)
THREAD_H = (0x0A, 0x60, 0xD0)  # the accent of the light theme
THREAD_V = (0xE8, 0xEC, 0xF4)
CENTERS = (0.3, 0.433, 0.567, 0.7)
HALF = 0.05  # half the width of a thread
FROM, TO = 0.19, 0.81  # where a thread begins and ends
CORNER = 0.22


def box(px, py, cx, cy, hx, hy, r):
    """Signed distance to a rounded box (negative inside), in units of the picture."""
    qx = abs(px - cx) - hx + r
    qy = abs(py - cy) - hy + r
    return math.hypot(max(qx, 0.0), max(qy, 0.0)) + min(max(qx, qy), 0.0) - r


def nearest(v):
    return min(range(4), key=lambda k: abs(v - CENTERS[k]))


def over(top, bottom):
    """`top` over `bottom`, both (r, g, b, a) with straight colour and a in 0..1."""
    ta, ba = top[3], bottom[3]
    a = ta + ba * (1 - ta)
    if a <= 0:
        return (0, 0, 0, 0)
    return tuple((top[i] * ta + bottom[i] * ba * (1 - ta)) / a for i in range(3)) + (a,)


def pixel(u, v, px):
    cover = lambda d: min(max(0.5 - d * px, 0.0), 1.0)
    base = (*INK, cover(box(u, v, 0.5, 0.5, 0.5, 0.5, CORNER)))
    if base[3] == 0:
        return base
    i, j = nearest(v), nearest(u)  # the row and the column of the thread this pixel is near
    mid = (FROM + TO) / 2
    half_len = (TO - FROM) / 2
    h = (*THREAD_H, cover(box(u, v, mid, CENTERS[i], half_len, HALF, HALF)))
    w = (*THREAD_V, cover(box(u, v, CENTERS[j], mid, HALF, half_len, HALF)))
    # Where a row and a column cross, each goes over the other in turn.
    first, second = (w, h) if (i + j) % 2 == 0 else (h, w)
    return over(second, over(first, base))


def png(size):
    rows = []
    for y in range(size):
        row = bytearray([0])
        for x in range(size):
            r, g, b, a = pixel((x + 0.5) / size, (y + 0.5) / size, size)
            # PNG wants straight colour; the edge pixels are blended with the ink already.
            row += bytes((round(r), round(g), round(b), round(a * 255)))
        rows.append(bytes(row))
    raw = b"".join(rows)

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def ico(images):
    """Entries of PNG data, which Windows has read since Vista."""
    head = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    entries, data = b"", b""
    for size, bytes_ in images:
        # A width of 0 means 256.
        entries += struct.pack(
            "<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(bytes_), offset + len(data)
        )
        data += bytes_
    return head + entries + data


def icns(images):
    """Blocks of PNG data: ic07 is 128 px, ic08 256, ic09 512, ic10 1024."""
    kinds = {128: b"ic07", 256: b"ic08", 512: b"ic09", 1024: b"ic10"}
    body = b"".join(
        kinds[size] + struct.pack(">I", 8 + len(bytes_)) + bytes_ for size, bytes_ in images
    )
    return b"icns" + struct.pack(">I", 8 + len(body)) + body


def main():
    out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "gallery", "assets", "icon")
    os.makedirs(out, exist_ok=True)
    sizes = {s: png(s) for s in (16, 32, 48, 128, 256, 512, 1024)}
    files = {
        "weft-1024.png": sizes[1024],
        "weft-256.png": sizes[256],
        "weft.ico": ico([(s, sizes[s]) for s in (16, 32, 48, 256)]),
        "weft.icns": icns([(s, sizes[s]) for s in (128, 256, 512, 1024)]),
    }
    for name, data in files.items():
        with open(os.path.join(out, name), "wb") as f:
            f.write(data)
        print(f"wrote {name} ({len(data)} bytes)")


if __name__ == "__main__":
    main()
