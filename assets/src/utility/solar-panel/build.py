"""A photovoltaic panel of 60 cells, 1.13 by 1.72 m, in its aluminium frame on two mounting rails, 8 cm high in all
(journal/D-004, D-011, lot 9t): laid on the roof's slope it is placed over, at its pitch, its long side up the slope,
its front (-y) the lower edge; elsewhere standing on the floor, tilted by its object. A field of panels is copies.
"""

import os
import sys

sys.dont_write_bytecode = True  # keep assets/src/ free of __pycache__
# The shared code is in `assets/src/_lib`, some folders of categories up.
_here = os.path.dirname(os.path.abspath(__file__))
while not os.path.isdir(os.path.join(_here, "_lib")) and os.path.dirname(_here) != _here:
    _here = os.path.dirname(_here)
sys.path.insert(0, os.path.join(_here, "_lib"))

from h3d_assets import box, main, material  # noqa: E402 (needs the path above)


def build():
    cells_colour = material("cells", (0.04, 0.07, 0.16), roughness=0.15, metallic=0.3)
    backsheet = material("backsheet", (0.85, 0.86, 0.88), roughness=0.6)
    aluminium = material("aluminium", (0.72, 0.74, 0.76), roughness=0.35, metallic=0.8)
    rail = material("rail", (0.45, 0.46, 0.48), roughness=0.5, metallic=0.6)
    width, length = 1.134, 1.722
    frame, depth = 0.035, 0.035
    rails = 0.045  # the rails' height under the frame
    top = rails + depth
    # The rails, across the slope, a quarter of the length in from each end, within the frame: the box is the
    # frame's, and copies side by side leave the gap Duplicate gives.
    for i, y in enumerate((-length / 4, length / 4)):
        box(f"rail_{i}", (width - 0.02, 0.04, rails), (0.0, y, rails / 2), rail)
    # The frame, its four sides, and the backsheet showing between the cells.
    box("frame_front", (width, frame, depth), (0.0, -length / 2 + frame / 2, rails + depth / 2), aluminium)
    box("frame_back", (width, frame, depth), (0.0, length / 2 - frame / 2, rails + depth / 2), aluminium)
    for i, x in enumerate((-width / 2 + frame / 2, width / 2 - frame / 2)):
        box(f"frame_side_{i}", (frame, length - 2 * frame, depth), (x, 0.0, rails + depth / 2), aluminium)
    inner_w, inner_l = width - 2 * frame, length - 2 * frame
    box("backsheet", (inner_w, inner_l, 0.01), (0.0, 0.0, top - 0.008), backsheet)
    # Six cells across, ten up the slope, a few millimetres of backsheet between them.
    across, up, gap = 6, 10, 0.004
    cell_w, cell_l = inner_w / across, inner_l / up
    for i in range(across):
        for j in range(up):
            x = -inner_w / 2 + (i + 0.5) * cell_w
            y = -inner_l / 2 + (j + 0.5) * cell_l
            box(f"cell_{i}_{j}", (cell_w - gap, cell_l - gap, 0.004), (x, y, top - 0.003), cells_colour)


main(build, "Solar panel", "A photovoltaic panel of 60 cells on its mounting rails.", placement="slope")
