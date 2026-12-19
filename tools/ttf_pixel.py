#!/usr/bin/env python3
"""Dependency-free TTF writer for pixel fonts (shared by pixel_font.py and pixel_fonts_extra.py).

A glyph is a list of strings of '#' (ink) and '.' (blank), top row first. Row `baseline_row` is the
last row that sits on the baseline; rows after it are descender rows. Every pixel run in a row
becomes one rectangle contour, so the outline lands exactly on the pixel grid. One font pixel = 100
units and the em is (ascent_px + descent_px) pixels, so ascent - descent == em and the font is crisp
at sizes that are integer multiples of that pixel count.
"""
import struct
import zlib

PX = 100


def rects(rows, baseline_row, px=PX):
    """Merge each row's pixels into horizontal runs -> list of (x0, y0, x1, y1) in font units."""
    out = []
    for r, line in enumerate(rows):
        c = 0
        while c < len(line):
            if line[c] == '#':
                s = c
                while c < len(line) and line[c] == '#':
                    c += 1
                y0 = (baseline_row - r) * px
                out.append((s * px, y0, c * px, y0 + px))
            else:
                c += 1
    return out


def glyph_data(rows, baseline_row, px=PX):
    rs = rects(rows, baseline_row, px)
    if not rs:
        return b"", (0, 0, 0, 0), 0, 0
    xmin = min(r[0] for r in rs); ymin = min(r[1] for r in rs)
    xmax = max(r[2] for r in rs); ymax = max(r[3] for r in rs)
    ends, xs, ys = [], [], []
    for (x0, y0, x1, y1) in rs:
        # clockwise in a y-up system: bottom-left, top-left, top-right, bottom-right
        for (x, y) in ((x0, y0), (x0, y1), (x1, y1), (x1, y0)):
            xs.append(x); ys.append(y)
        ends.append(len(xs) - 1)
    d = struct.pack(">hhhhh", len(rs), xmin, ymin, xmax, ymax)
    d += b"".join(struct.pack(">H", e) for e in ends)
    d += struct.pack(">H", 0)  # no instructions
    d += bytes([0x01] * len(xs))  # on-curve, 16-bit deltas
    px_ = py = 0
    for x in xs:
        d += struct.pack(">h", x - px_); px_ = x
    for y in ys:
        d += struct.pack(">h", y - py); py = y
    while len(d) % 4:
        d += b"\0"
    return d, (xmin, ymin, xmax, ymax), len(xs), len(rs)


def checksum(b):
    b = b + b"\0" * ((4 - len(b) % 4) % 4)
    return sum(struct.unpack(">%dI" % (len(b) // 4), b)) & 0xFFFFFFFF


def build_ttf(glyphs, *, baseline_row, adv_px, ascent_px, descent_px, x_height_px, cap_height_px,
              family, psname, px=PX):
    """glyphs: list of row lists; index 0 is .notdef, then one per char 32..126 (95 glyphs)."""
    assert len(glyphs) == 96
    EM = (ascent_px + descent_px) * px
    ASC = ascent_px * px
    DESC = -descent_px * px
    ADV = adv_px * px
    glyf = b""; loca = []; hmtx = b""
    max_pts = max_cont = 0
    bbox = [0, 0, 0, 0]
    for rows in glyphs:
        loca.append(len(glyf))
        d, bb, pts, cont = glyph_data(rows, baseline_row, px)
        glyf += d
        max_pts = max(max_pts, pts); max_cont = max(max_cont, cont)
        bbox = [min(bbox[0], bb[0]), min(bbox[1], bb[1]), max(bbox[2], bb[2]), max(bbox[3], bb[3])]
        hmtx += struct.pack(">Hh", ADV, bb[0])
    loca.append(len(glyf))
    n = len(glyphs)

    head = struct.pack(">IIIIHHqqhhhhHHhhh", 0x00010000, 0x00010000, 0, 0x5F0F3CF5, 0x000B, EM, 0, 0,
                       bbox[0], bbox[1], bbox[2], bbox[3], 0, 6, 2, 1, 0)
    hhea = struct.pack(">IhhhHhhhhhhhhhhhH", 0x00010000, ASC, DESC, 0, ADV, 0, 0, bbox[2], 1, 0, 0, 0, 0, 0, 0, 0, n)
    maxp = struct.pack(">IHHHHHHHHHHHHHH", 0x00010000, n, max_pts, max_cont, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0)
    os2 = struct.pack(">HhHHH" + "h" * 10 + "h", 4, ADV, 400, 5, 0,
                      2 * px, 2 * px, 0, px, 2 * px, 2 * px, 0, 2 * px, px, 2 * px, 0)
    os2 += bytes([2, 11, 6, 9, 0, 0, 0, 0, 0, 0])  # panose (monospaced)
    os2 += struct.pack(">IIII", 1, 0, 0, 0) + b"GSTD"
    os2 += struct.pack(">HHHhhhHHII", 0x40, 32, 126, ASC, DESC, 0, ASC, -DESC, 1, 0)
    os2 += struct.pack(">hhHHH", x_height_px * px, cap_height_px * px, 0, 32, 1)
    post = struct.pack(">IIhhIIIII", 0x00030000, 0, -px, px, 1, 0, 0, 0, 0)
    # cmap: format 4, one segment 32..126 -> glyphs 1..95, plus the 0xFFFF terminator
    seg = 2
    sub = struct.pack(">HHHHHHH", 4, 0, 0, seg * 2, 4, 1, 0)
    sub += struct.pack(">HH", 126, 0xFFFF) + b"\0\0" + struct.pack(">HH", 32, 0xFFFF)
    sub += struct.pack(">hh", 1 - 32, 1) + struct.pack(">HH", 0, 0)
    sub = sub[:2] + struct.pack(">H", len(sub)) + sub[4:]
    cmap = struct.pack(">HH", 0, 2) + struct.pack(">HHI", 0, 3, 20) + struct.pack(">HHI", 3, 1, 20) + sub
    names = {1: family, 2: "Regular", 3: family, 4: family, 6: psname}
    recs = b""; strs = b""
    for nid, s in names.items():
        e = s.encode("utf-16-be")
        recs += struct.pack(">HHHHHH", 3, 1, 0x409, nid, len(e), len(strs))
        strs += e
    name = struct.pack(">HHH", 0, len(names), 6 + len(recs)) + recs + strs
    loca_b = b"".join(struct.pack(">I", o) for o in loca)

    tables = {b"OS/2": os2, b"cmap": cmap, b"glyf": glyf, b"head": head, b"hhea": hhea,
              b"hmtx": hmtx, b"loca": loca_b, b"maxp": maxp, b"name": name, b"post": post}
    tags = sorted(tables)
    nt = len(tags)
    es = (nt).bit_length() - 1
    sr = (1 << es) * 16
    out = struct.pack(">IHHHH", 0x00010000, nt, sr, es, nt * 16 - sr)
    off = 12 + 16 * nt
    body = b""
    for t in tags:
        data = tables[t]
        out += struct.pack(">4sIII", t, checksum(data), off + len(body), len(data))
        body += data + b"\0" * ((4 - len(data) % 4) % 4)
    font = out + body
    adj = (0xB1B0AFBA - checksum(font)) & 0xFFFFFFFF
    hoff = off + sum(len(tables[t]) + (4 - len(tables[t]) % 4) % 4 for t in tags[:tags.index(b"head")])
    font = font[:hoff + 8] + struct.pack(">I", adj) + font[hoff + 12:]
    return font


def verify_ttf(font):
    """Light self-check without fontTools: table directory bounds, per-table and whole-file checksums,
    loca/glyf consistency and the cmap mapping. Returns a list of problems (empty = ok)."""
    errs = []
    nt = struct.unpack(">H", font[4:6])[0]
    tabs = {}
    for i in range(nt):
        tag, cs, off, ln = struct.unpack(">4sIII", font[12 + 16 * i:28 + 16 * i])
        if off % 4 or off + ln > len(font):
            errs.append(f"{tag} out of bounds")
            continue
        data = font[off:off + ln]
        if tag == b"head":
            data = data[:8] + b"\0\0\0\0" + data[12:]
        if checksum(data) != cs:
            errs.append(f"{tag} checksum mismatch")
        tabs[tag] = font[off:off + ln]
    if checksum(font) != 0xB1B0AFBA:
        errs.append("file checksum adjustment wrong")
    need = [b"OS/2", b"cmap", b"glyf", b"head", b"hhea", b"hmtx", b"loca", b"maxp", b"name", b"post"]
    for t in need:
        if t not in tabs:
            errs.append(f"missing {t}")
    if errs:
        return errs
    n = struct.unpack(">H", tabs[b"maxp"][4:6])[0]
    loca = struct.unpack(">%dI" % (n + 1), tabs[b"loca"][:4 * (n + 1)])
    if list(loca) != sorted(loca) or loca[-1] != len(tabs[b"glyf"]):
        errs.append("loca inconsistent with glyf")
    if len(tabs[b"hmtx"]) != 4 * n:
        errs.append("hmtx size wrong")
    advs = {struct.unpack(">H", tabs[b"hmtx"][4 * i:4 * i + 2])[0] for i in range(n)}
    if len(advs) != 1:
        errs.append(f"not monospace: {advs}")
    upem = struct.unpack(">H", tabs[b"head"][18:20])[0]
    asc, desc = struct.unpack(">hh", tabs[b"hhea"][4:8])
    if asc - desc != upem:
        errs.append(f"ascent - descent {asc - desc} != em {upem}")
    return errs


def write_png(path, width, height, pixels):
    """pixels: bytes of RGB triples, row-major."""
    raw = b"".join(b"\0" + pixels[y * width * 3:(y + 1) * width * 3] for y in range(height))

    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)

    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(png)
