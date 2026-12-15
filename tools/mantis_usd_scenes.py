#!/usr/bin/env python3
"""Fetches open production USD scenes into tests/production/usd/ (git ignores it) for the Mantis USD checks.

They come from the Academy Software Foundation's USD Assets Working Group (https://github.com/usd-wg/assets), at a
fixed revision so the checks read the same files each time. Only scenes whose licence lets them be copied, shown
and handed on with credit are fetched; docs/MANTIS_USD_SCENES.md gives each one's credit and licence:

    OpenChessSet        CC BY 4.0, the Academy Software Foundation (references, variants, inherits, materials)
    StandardShaderBall  CC BY 4.0, Fabrice Macagno and the USD Assets Working Group (sublayers, many materials)
    Teapot              CC0, after the Poly Haven tea set (payloads, draw modes, textures)
    Vehicles            CC0, Robin-Yann Storm after Kenney (variant sets that swap whole vehicles and wheels)

They are not copied into the repository: they are large (about 80 MB together) and the checks need them only on the
machine that runs them. Tests and checks that use them skip when the folder is absent.

    python3 tools/mantis_usd_scenes.py [--force]

Needs git and a network. With neither, it says so and returns 1; nothing already fetched is touched.
"""

import os
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEST = os.path.join(ROOT, "tests", "production", "usd")
REPO = "https://github.com/usd-wg/assets.git"
REVISION = "091bb5c6f8eb665ad4cf9d6c10025cecc07eda88"  # main on 29/10/2026

# (folder in the working group's full_assets, the stage the checks open, licence)
SCENES = [
    ("OpenChessSet", "chess_set.usda", "CC BY 4.0"),
    ("StandardShaderBall", "standard_shader_ball_scene.usda", "CC BY 4.0"),
    ("Teapot", "Teapot.usd", "CC0"),
    ("Vehicles", "USD_Mini_Car_Kit/assets/vehicles/vehicleVariants.usda", "CC0"),
]


def run(args, cwd=None):
    return subprocess.run(args, cwd=cwd, check=True, capture_output=True, text=True, timeout=1800)


def main():
    force = "--force" in sys.argv[1:]
    if not force and all(os.path.isfile(os.path.join(DEST, d, stage)) for d, stage, _ in SCENES):
        print(f"already fetched in {DEST}")
        return 0
    if shutil.which("git") is None:
        print("git is not installed: cannot fetch the scenes", file=sys.stderr)
        return 1
    work = DEST + ".part"
    shutil.rmtree(work, ignore_errors=True)
    os.makedirs(work)
    try:
        # A sparse, blobless fetch of the one revision: only the four folders' files come down.
        run(["git", "init", "-q"], cwd=work)
        run(["git", "remote", "add", "origin", REPO], cwd=work)
        run(["git", "sparse-checkout", "set", "--no-cone"] + [f"/full_assets/{d}/" for d, _, _ in SCENES], cwd=work)
        run(["git", "fetch", "-q", "--depth", "1", "--filter=blob:none", "origin", REVISION], cwd=work)
        run(["git", "checkout", "-q", "FETCH_HEAD"], cwd=work)
    except (subprocess.CalledProcessError, subprocess.TimeoutExpired, OSError) as e:
        detail = getattr(e, "stderr", "") or str(e)
        print(f"not fetched: {detail.strip()}", file=sys.stderr)
        shutil.rmtree(work, ignore_errors=True)
        return 1
    missing = [d for d, stage, _ in SCENES if not os.path.isfile(os.path.join(work, "full_assets", d, stage))]
    if missing:
        print(f"not fetched: {', '.join(missing)} missing at {REVISION}", file=sys.stderr)
        shutil.rmtree(work, ignore_errors=True)
        return 1
    # Only a whole set replaces what was there.
    shutil.rmtree(DEST, ignore_errors=True)
    os.makedirs(os.path.dirname(DEST), exist_ok=True)
    os.replace(os.path.join(work, "full_assets"), DEST)
    shutil.rmtree(work, ignore_errors=True)
    for d, stage, licence in SCENES:
        print(f"{d}: {os.path.join(DEST, d, stage)} ({licence})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
