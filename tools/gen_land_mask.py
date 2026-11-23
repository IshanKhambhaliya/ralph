"""Rasterize Natural Earth land polygons into the bit mask embedded by `src/market/globe.rs`.

Usage:
    curl -LO https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson/ne_50m_land.geojson
    python3 tools/gen_land_mask.py ne_50m_land.geojson assets/land_mask.bin

Output: WIDTH x HEIGHT bits, row-major from lat +90 (top) to -90, lon -180 (left) to +180,
MSB-first within each byte. A bit is 1 when the cell centre is on land.
Natural Earth data is public domain (https://www.naturalearthdata.com).
"""

import json
import sys

WIDTH, HEIGHT = 720, 360  # 0.5 degree cells


def rings(geometry):
    polys = geometry["coordinates"] if geometry["type"] == "MultiPolygon" else [geometry["coordinates"]]
    for poly in polys:
        yield from poly  # outer ring + holes; even-odd fill handles holes


def main(src, dst):
    edges = []
    for feature in json.load(open(src))["features"]:
        for ring in rings(feature["geometry"]):
            for (x1, y1), (x2, y2) in zip(ring, ring[1:] + ring[:1]):
                if y1 != y2:
                    edges.append((x1, y1, x2, y2))

    bits = bytearray(WIDTH * HEIGHT // 8)
    for row in range(HEIGHT):
        lat = 90 - (row + 0.5) * 180 / HEIGHT
        xs = sorted(
            x1 + (lat - y1) * (x2 - x1) / (y2 - y1)
            for x1, y1, x2, y2 in edges
            if (y1 <= lat < y2) or (y2 <= lat < y1)
        )
        for start, end in zip(xs[0::2], xs[1::2]):
            for col in range(WIDTH):
                lon = -180 + (col + 0.5) * 360 / WIDTH
                if start <= lon < end:
                    i = row * WIDTH + col
                    bits[i // 8] |= 0x80 >> (i % 8)

    open(dst, "wb").write(bits)
    land = sum(bin(b).count("1") for b in bits)
    print(f"wrote {dst}: {WIDTH}x{HEIGHT}, {land / (WIDTH * HEIGHT):.1%} land cells")


if __name__ == "__main__":
    main(*sys.argv[1:3])
