"""Draws examples/mantis/sourceimages/gobo_window.png, the arched window the gobo in `the_last_act` throws on the
backdrop: white panes between black glazing bars, softened a little. Made for the repository; run from its root."""

import math

from PIL import Image, ImageDraw, ImageFilter

SIZE = 512
im = Image.new("L", (SIZE, SIZE), 0)
d = ImageDraw.Draw(im)
x0, x1, top, bottom, bar = 136, 376, 150, 440, 10
# A rectangle with a half circle over it.
d.rectangle([x0, top, x1, bottom], fill=255)
d.pieslice([x0, top - 120, x1, top + 120], 180, 360, fill=255)
# Glazing bars: two upright, three across, three fanning out in the arch.
for x in (x0 + (x1 - x0) // 3, x0 + 2 * (x1 - x0) // 3):
    d.rectangle([x - bar // 2, top - 120, x + bar // 2, bottom], fill=0)
for y in (top, top + (bottom - top) // 3, top + 2 * (bottom - top) // 3):
    d.rectangle([x0, y - bar // 2, x1, y + bar // 2], fill=0)
cx, cy = (x0 + x1) // 2, top
for a in (210, 270, 330):
    r = math.radians(a)
    d.line([cx, cy, cx + 130 * math.cos(r), cy + 130 * math.sin(r)], fill=0, width=bar)
im = im.filter(ImageFilter.GaussianBlur(2.5))
Image.merge("RGB", (im, im, im)).save("examples/mantis/sourceimages/gobo_window.png", optimize=True)
