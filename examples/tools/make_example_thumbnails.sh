#!/usr/bin/env bash
# The gallery's pictures (File > Examples > Browse): each example scene rendered by Harold, with no display, into
# `name.thumb.png` beside it. `name.txt` may give the frame (`frame: 60`; the scene is played up to it from its start,
# so a simulation has run) and the camera (`camera: shotCam`); else the frame the scene was saved at, through the
# scene's own renderable camera, or persp when it has none. `picture: view` takes it from the view instead, under
# Xvfb, for what Harold does not draw (particles, curves, joints); that needs xvfb-run and ImageMagick. `picture: comp`
# takes it from what the scene's first compositing Write node (azCompWrite) writes at the frame (1 when none is
# given), for a Compositing example whose point is its network's picture; it needs ImageMagick. `before:` is
# a line of MEL run just before the picture is taken.
#
#   examples/tools/make_example_thumbnails.sh [--app build/Aztek/AppRun] [--samples 6] [--missing] [filter ...]
#
# --missing makes only the pictures not there yet; a filter keeps the scenes whose path holds it. A scene that fails to
# render is named at the end and the script exits 1; the others are still made.
set -uo pipefail
cd "$(dirname "$0")/../.."
APP=build/Aztek/AppRun SAMPLES=6 MISSING=0 FILTERS=()
while [ $# -gt 0 ]; do
  case "$1" in
    --app) APP=$2; shift ;;
    --samples) SAMPLES=$2; shift ;;
    --missing) MISSING=1 ;;
    *) FILTERS+=("$1") ;;
  esac
  shift
done
[ -x "$APP" ] || { echo "no Aztek at $APP: build first (./build.sh) or pass --app"; exit 1; }
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
FAILED=()
while IFS= read -r scene; do
  case "$scene" in examples/tools/*|examples/scripts/*|examples/textures/*|*/ref_*) continue ;; esac
  if [ ${#FILTERS[@]} -gt 0 ]; then
    keep=0
    for f in "${FILTERS[@]}"; do [[ "$scene" == *"$f"* ]] && keep=1; done
    [ $keep = 1 ] || continue
  fi
  out=${scene%.ma}.thumb.png
  [ $MISSING = 1 ] && [ -f "$out" ] && continue
  about=${scene%.ma}.txt
  frame=$(sed -n 's/^frame:[[:space:]]*\([-0-9.]*\).*/\1/p' "$about" 2>/dev/null | head -1)
  camera=$(sed -n 's/^camera:[[:space:]]*\([A-Za-z0-9_:|]*\).*/\1/p' "$about" 2>/dev/null | head -1)
  picture=$(sed -n 's/^picture:[[:space:]]*\([a-z]*\).*/\1/p' "$about" 2>/dev/null | head -1)
  before=$(sed -n 's/^before:[[:space:]]*//p' "$about" 2>/dev/null | head -1)
  rm -rf "$TMP"/*
  start=$(date +%s)
  made=
  if [ "$picture" = comp ]; then
    {
      echo "file -f -o \"$PWD/$scene\";"
      echo "$before"
      echo "string \$w[] = \`ls -type azCompWrite\`;"
      echo "setAttr -type \"string\" (\$w[0] + \".file\") \"$TMP/comp.png\";"
      echo "compRun -frame ${frame:-1} \$w[0];"
    } > "$TMP/comp.mel"
    if timeout 600 "$APP" --batch --script "$TMP/comp.mel" < /dev/null > "$TMP/log" 2>&1 && [ -s "$TMP/comp.png" ] \
        && convert "$TMP/comp.png" -resize 480x270! "$TMP/thumb.png" >> "$TMP/log" 2>&1; then
      made=$TMP/thumb.png
    fi
  elif [ "$picture" = view ]; then
    [ -n "$frame" ] && echo "{ float \$f; for (\$f = \`playbackOptions -q -min\`; \$f <= $frame; \$f++) currentTime \$f; }" > "$TMP/view.mel"
    [ -n "$frame" ] || echo "" > "$TMP/view.mel"
    echo "$before" >> "$TMP/view.mel"
    # The view's picture, cut to 16 by 9 about its middle (leaving out the camera's name and the axes in its corners).
    if timeout 600 xvfb-run -a -s "-screen 0 1700x1050x24" "$APP" --script "$TMP/view.mel" --viewport-screenshot "$TMP/view.png" "$PWD/$scene" < /dev/null > "$TMP/log" 2>&1 \
        && [ -s "$TMP/view.png" ] && convert "$TMP/view.png" -gravity center -crop "$(identify -format '%w' "$TMP/view.png")x$(( $(identify -format '%w' "$TMP/view.png") * 9 / 16 ))+0+0" +repage -resize 480x270! "$TMP/thumb.png" >> "$TMP/log" 2>&1; then
      made=$TMP/thumb.png
    fi
  else
    {
      echo "file -f -o \"$PWD/$scene\";"
      [ -n "$frame" ] && echo "{ float \$f; for (\$f = \`playbackOptions -q -min\`; \$f <= $frame; \$f++) currentTime \$f; }"
      echo "$before"
      echo "setAttr defaultHaroldRenderOptions.AASamples $SAMPLES;"
      if [ -n "$camera" ]; then
        echo "string \$cam = \"$camera\";"
      else
        echo "string \$cam = \"persp\"; for (\$c in \`ls -type camera\`) { string \$t[] = \`listRelatives -parent \$c\`; if (getAttr(\$c + \".renderable\") && stringArrayFind(\$t[0], 0, {\"persp\", \"top\", \"front\", \"side\"}) < 0) { \$cam = \$t[0]; break; } }"
      fi
      echo "hrender -width 480 -height 270 -camera \$cam;"
      echo "renderWindowEditor -e -writeImage \"$TMP/thumb.png\" renderView;"
    } > "$TMP/thumb.mel"
    # A render that hangs is ended: a picture is not worth more than ten minutes.
    if timeout 600 "$APP" --batch --script "$TMP/thumb.mel" < /dev/null > "$TMP/log" 2>&1 && [ -s "$TMP/thumb.png" ]; then
      made=$TMP/thumb.png
    fi
  fi
  if [ -n "$made" ]; then
    mv "$made" "$out"
    echo "$out ($(( $(date +%s) - start )) s)"
  else
    echo "FAILED $scene:"; tail -5 "$TMP/log"
    FAILED+=("$scene")
  fi
done < <(find examples -name '*.ma' | sort)
if [ ${#FAILED[@]} -gt 0 ]; then
  printf 'not made: %s\n' "${FAILED[@]}"
  exit 1
fi
