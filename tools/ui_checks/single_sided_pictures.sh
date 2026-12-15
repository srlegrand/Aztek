#!/usr/bin/env bash
# The pictures of single-sided meshes in the viewport (plan items 8c7 and 8c8), under Xvfb.
#   docs/mantis-viewport-single-sided.png: the unit scene tests/unit_scenes/viewport/single_and_double_sided.ma drawn
#     from in front and from behind, each with the panel's Backface Culling off.
#   docs/mantis-viewport-mirrored.png: the unit scene tests/unit_scenes/viewport/mirrored_shapes_culled.ma the same way.
#   docs/mantis-usd-props-named-alike.png: the unit scene tests/unit_scenes/usd/props_named_alike_shade_and_round_trip.usda
#     imported into nodes as it is, every prop single-sided, in the whole window.
# Usage: tools/ui_checks/single_sided_pictures.sh build/Aztek/AppRun [folder, docs by default]
set -euo pipefail
app=$(realpath "$1")
root=$(cd "$(dirname "$0")/../.." && pwd)
out=$(realpath "${2:-$root/docs}")
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
export AZTEK_PREFS="$work/prefs" XDG_CONFIG_HOME="$work/config" AZTEK_APP_DIR="$work/aztek" MAYA_APP_DIR="$work/maya"
mkdir -p "$MAYA_APP_DIR"

for scene_cam in single_and_double_sided:front single_and_double_sided:behind mirrored_shapes_culled:front mirrored_shapes_culled:behind; do
    scene=${scene_cam%%:*} cam=${scene_cam##*:}
    shot="$scene-$cam"
    cat > "$work/$shot.py" <<EOF
import sys
import maya.cmds as cmds
import maya.mel
cmds.file("$root/tests/unit_scenes/viewport/$scene.ma", open=True, force=True)
cmds.lookThru("$cam")
# A little wider and higher than the test's view, so the mirrored plane is whole and the words below clear the row.
cmds.setAttr("$cam.orthographicWidth", 18)
cmds.setAttr("$cam.translateY", -0.4)
for p in cmds.getPanel(type='modelPanel') or []:
    cmds.modelEditor(p, e=True, backfaceCulling=False, displayAppearance='smoothShaded', displayTextures=True, grid=False, cameras=False)
maya.mel.eval('headsUpDisplay -e -layoutVisibility 0')
cmds.playblast(filename="$work/$shot", format='image', compression='png', widthHeight=[800, 500], percent=100, frame=[1],
               framePadding=1, showOrnaments=False, viewer=False, forceOverwrite=True, throwOnError=True)
sys.stdout.flush()
cmds.quit(force=True, exitCode=0)
EOF
    xvfb-run -a -s "-screen 0 1100x800x24" "$app" --view-only 800x500 --script "$work/$shot.py" > "$work/$shot.log" 2>&1
    test -f "$work/$shot.1.png" || { cat "$work/$shot.log" >&2; exit 1; }
done
label() {
    convert "$1" -gravity south -fill '#e8e8e8' -pointsize 22 -annotate +0+18 "$2" "$3"
}
label "$work/single_and_double_sided-front.1.png" "From +Z: both planes; only the double-sided box shows its inside" "$work/front.png"
label "$work/single_and_double_sided-behind.1.png" "From -Z: the red plane and its mirror are left out, the blue box shows its outside" "$work/behind.png"
convert "$work/front.png" "$work/behind.png" +append -bordercolor '#2b2b2b' -border 8 "$out/mantis-viewport-single-sided.png"
label "$work/mirrored_shapes_culled-front.1.png" "From +Z: all but the plane mirrored in Z, which faces -Z" "$work/mfront.png"
label "$work/mirrored_shapes_culled-behind.1.png" "From -Z: the plane mirrored in Z alone" "$work/mbehind.png"
convert "$work/mfront.png" "$work/mbehind.png" +append -bordercolor '#2b2b2b' -border 8 "$out/mantis-viewport-mirrored.png"

cat > "$work/props.py" <<EOF
import maya.cmds as cmds
cmds.mayaUSDImport(file="$root/tests/unit_scenes/usd/props_named_alike_shade_and_round_trip.usda")
cmds.setAttr("persp.translate", 34, 26, 48)
cmds.setAttr("persp.rotate", -26, 30, 0)
cmds.viewFit("persp", all=True)
cmds.select(clear=True)
EOF
xvfb-run -a -s "-screen 0 1600x980x24" "$app" --script "$work/props.py" --screenshot "$out/mantis-usd-props-named-alike.png" > "$work/props.log" 2>&1 || { cat "$work/props.log" >&2; exit 1; }
echo "written: $out/mantis-viewport-single-sided.png $out/mantis-viewport-mirrored.png $out/mantis-usd-props-named-alike.png"
