# Holds every unit scene in each of the three scene forms: beside each `X.ma` in tests/unit_scenes/ (at any depth),
# `X.aza` (Aztek's own text) and `X.azb` (its binary), each the `.ma` opened and saved in that form.
# crates/aztek_host/tests/scene_format.rs opens all three on every run and fails on a scene they do not agree on, or on
# a `.ma` without both. make_mantis_unit_scenes.mel runs this at its end; to run it alone, from the repository root:
#   ./build/Aztek/AppRun --batch --script examples/tools/save_unit_scenes_in_every_form.py
# Only scenes newer than their forms are saved again, unless AZTEK_ALL_FORMS=1 is set.

import os

import maya.mel as mel

root = os.path.join(os.getcwd(), "tests", "unit_scenes")
if not os.path.isdir(root):
    raise RuntimeError("save_unit_scenes_in_every_form: run from the repository root (no %s)" % root)

every = os.environ.get("AZTEK_ALL_FORMS") == "1"
saved, failed = 0, []
for folder, _dirs, files in sorted(os.walk(root)):
    for name in sorted(files):
        if not name.endswith(".ma"):
            continue
        ma = os.path.join(folder, name).replace("\\", "/")
        stem = ma[:-3]
        forms = [(stem + ".aza", "aztekAscii"), (stem + ".azb", "aztekBinary")]
        if not every and all(os.path.exists(p) and os.path.getmtime(p) >= os.path.getmtime(ma) for p, _ in forms):
            continue
        try:
            for path, kind in forms:
                mel.eval('file -f -o "%s";' % ma)
                mel.eval('file -rename "%s"; file -f -save -type "%s";' % (path, kind))
            saved += 1
        except Exception as e:  # one scene that will not save is reported and the rest still go
            failed.append("%s: %s" % (os.path.relpath(ma, root), e))
mel.eval("file -f -new;")
print("save_unit_scenes_in_every_form: %d scenes saved as .aza and .azb" % saved)
if failed:
    raise RuntimeError("save_unit_scenes_in_every_form: %d scenes did not save:\n%s" % (len(failed), "\n".join(failed)))
