"""A double bed, 160 by 200 cm: its frame, mattress, two pillows and its headboard at its back (+y) (journal/D-004,
D-new-asset-library): its usual size; placed, the core scales it onto its object's box, its front facing -y.
"""

import os
import sys

sys.dont_write_bytecode = True  # keep assets/src/ free of __pycache__
# The shared code is in `assets/src/_lib`, some folders of categories up.
_here = os.path.dirname(os.path.abspath(__file__))
while not os.path.isdir(os.path.join(_here, "_lib")) and os.path.dirname(_here) != _here:
    _here = os.path.dirname(_here)
sys.path.insert(0, os.path.join(_here, "_lib"))

from h3d_assets import bevel, box, main, material  # noqa: E402 (needs the path above)


def build():
    wood = material("wood", (0.55, 0.4, 0.27), roughness=0.6)
    linen = material("linen", (0.93, 0.92, 0.88), roughness=0.8)
    box("frame", (1.66, 2.08, 0.30), (0.0, 0.0, 0.15), wood)
    bevel(box("mattress", (1.60, 2.00, 0.22), (0.0, 0.0, 0.41), linen), 0.04)
    for i, x in enumerate((-0.40, 0.40)):
        bevel(box(f"pillow_{i}", (0.65, 0.40, 0.12), (x, 0.75, 0.58), linen), 0.05)
    box("headboard", (1.66, 0.06, 1.00), (0.0, 1.07, 0.50), wood)


main(
    build,
    "Double bed",
    "A double bed, 160 by 200 cm: its frame, mattress, two pillows and its headboard at its back (+y).",
)
