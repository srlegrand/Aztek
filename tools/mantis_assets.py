#!/usr/bin/env python3
"""Fetches the images the Mantis examples share into examples/mantis/sourceimages/ and writes their credits.

Every one is from Poly Haven (https://polyhaven.com), under CC0: they may be copied, changed and handed on with no
condition. Credit is not required; docs/MANTIS_ASSETS.md gives it all the same. The files are in the repository
already; this script says where they came from and fetches them again (a missing one, or all with --force).

    python3 tools/mantis_assets.py [--force]

Each file's MD5 is checked against what Poly Haven's API gives for it. A file that cannot be fetched is said and
skipped: the examples still open without it, a file node with no image reads as its default colour.
"""

import hashlib
import json
import os
import sys
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEST = os.path.join(ROOT, "examples", "mantis", "sourceimages")
API = "https://api.polyhaven.com"

# (Poly Haven id, kind, the name it has here). Textures are the colour (diffuse) map at 1k, HDRIs the .hdr at 1k.
ASSETS = [
    ("red_brick_03", "texture", "brick.jpg"),
    ("wood_table_001", "texture", "wood.jpg"),
    ("cobblestone_floor_01", "texture", "cobbles.jpg"),
    ("fabric_pattern_07", "texture", "fabric.jpg"),
    ("rusty_metal_02", "texture", "rust.jpg"),
    ("forest_ground_04", "texture", "ground.jpg"),
    ("kloppenheim_06_puresky", "hdri", "sky_clear.hdr"),
    ("aerial_grass_rock", "texture", "grass.jpg"),
    ("brown_planks_05", "texture", "planks.jpg"),
    ("bark_brown_02", "texture", "bark.jpg"),
    ("citrus_orchard_puresky", "hdri", "sky_orchard.hdr"),
    ("asphalt_track", "texture", "asphalt.jpg"),
]


# Poly Haven refuses Python's own User-Agent; it asks callers of its API to name themselves.
HEADERS = {"User-Agent": "aztek-mantis-examples/1.0 (https://github.com/srlegrand/Aztek)"}


def fetch(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers=HEADERS), timeout=60)


def get_json(url):
    with fetch(url) as r:
        return json.load(r)


def md5(path):
    h = hashlib.md5()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def main():
    force = "--force" in sys.argv[1:]
    os.makedirs(DEST, exist_ok=True)
    credits = []
    failed = 0
    for pid, kind, name in ASSETS:
        path = os.path.join(DEST, name)
        try:
            files = get_json(f"{API}/files/{pid}")
            info = get_json(f"{API}/info/{pid}")
        except Exception as e:  # no network, a moved asset: say so and go on
            print(f"{pid}: not reached ({e})", file=sys.stderr)
            failed += 1
            continue
        try:
            # A texture's colour map is Diffuse, or col_1 for those that come in several colours.
            entry = files.get("Diffuse", files.get("col_1"))["1k"]["jpg"] if kind == "texture" else files["hdri"]["1k"]["hdr"]
        except (KeyError, TypeError):
            print(f"{pid}: no 1k {'colour map' if kind == 'texture' else 'HDRI'} listed", file=sys.stderr)
            failed += 1
            continue
        if force or not os.path.isfile(path) or md5(path) != entry["md5"]:
            tmp = path + ".part"
            try:
                with fetch(entry["url"]) as r, open(tmp, "wb") as out:
                    out.write(r.read())
                if md5(tmp) != entry["md5"]:
                    raise ValueError("MD5 differs from Poly Haven's")
                os.replace(tmp, path)
                print(f"{name}: fetched from {entry['url']}")
            except Exception as e:
                if os.path.exists(tmp):
                    os.remove(tmp)
                print(f"{name}: not fetched ({e})", file=sys.stderr)
                failed += 1
                continue
        authors = ", ".join(info.get("authors", {}).keys())
        credits.append((name, info.get("name", pid), pid, authors, kind))
    if failed:
        # The credits are written only from a full set, so a run with no network leaves them as they were.
        return 1
    with open(os.path.join(ROOT, "docs", "MANTIS_ASSETS.md"), "w") as f:
        f.write("# Images the Mantis examples share\n\n")
        f.write("In `examples/mantis/sourceimages/`, fetched by `tools/mantis_assets.py`. All are from Poly Haven\n")
        f.write("(https://polyhaven.com) under CC0 (https://creativecommons.org/publicdomain/zero/1.0/): free to copy,\n")
        f.write("change and hand on, credit not required. It is given here all the same.\n\n")
        f.write("| File | Asset | By | Kind |\n|---|---|---|---|\n")
        for name, title, pid, authors, kind in credits:
            what = "colour map, 1k JPEG" if kind == "texture" else "HDRI, 1k Radiance .hdr"
            f.write(f"| `{name}` | [{title}](https://polyhaven.com/a/{pid}) | {authors} | {what} |\n")
        f.write("\nThe procedural textures (checker, ramp, noise, marble, wood, granite and the rest) are shading nodes\n")
        f.write("made by `examples/tools/make_mantis_examples.mel`; they hold no image.\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
