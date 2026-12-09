"""A slatted garden table for six, 160 by 90 cm, 74 cm high, its legs braced; on a floor, not the site, as it may
stand on a terrace of a storey, as the garden bench does (journal/D-004, D-011): placed, the core scales it onto
its object's box, its front facing -y.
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
    wood = material("wood", (0.62, 0.52, 0.4), roughness=0.7)
    length, width, height = 1.60, 0.90, 0.74
    slats = 7
    for k in range(slats):
        y = -width / 2 + (k + 0.5) * width / slats
        box(f"top_{k}", (length, width / slats - 0.012, 0.03), (0.0, y, height - 0.015), wood)
    for j, y in enumerate((-width / 2 + 0.06, width / 2 - 0.06)):
        box(f"apron_{j}", (length - 0.2, 0.025, 0.08), (0.0, y, height - 0.07), wood)
    for i, x in enumerate((-length / 2 + 0.1, length / 2 - 0.1)):
        box(f"apron_end_{i}", (0.025, width - 0.12, 0.08), (x, 0.0, height - 0.07), wood)
        for j, y in enumerate((-width / 2 + 0.06, width / 2 - 0.06)):
            box(f"leg_{i}_{j}", (0.06, 0.06, height - 0.03), (x, y, (height - 0.03) / 2), wood)
        box(f"foot_{i}", (0.05, width - 0.12, 0.05), (x, 0.0, 0.15), wood)
    box("stretcher", (length - 0.2, 0.05, 0.05), (0.0, 0.0, 0.15), wood)


main(build, "Garden table", "A slatted garden table, its legs braced.")
