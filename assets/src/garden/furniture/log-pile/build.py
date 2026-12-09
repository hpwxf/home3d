"""A pile of logs on a pallet: logs half a metre long, stacked in rows narrowing upwards (journal/D-004,
D-new-asset-library): placed, the core scales it onto its object's box, its front facing -y.
"""

import os
import random
import sys

sys.dont_write_bytecode = True  # keep assets/src/ free of __pycache__
# The shared code is in `assets/src/_lib`, some folders of categories up.
_here = os.path.dirname(os.path.abspath(__file__))
while not os.path.isdir(os.path.join(_here, "_lib")) and os.path.dirname(_here) != _here:
    _here = os.path.dirname(_here)
sys.path.insert(0, os.path.join(_here, "_lib"))

from h3d_assets import box, cylinder, main, material  # noqa: E402 (needs the path above)


def build():
    pallet = material("pallet", (0.6, 0.5, 0.36), roughness=0.8)
    bark = material("bark", (0.42, 0.33, 0.24), roughness=0.9)
    rng = random.Random("log-pile")
    box("pallet", (1.2, 0.8, 0.12), (0.0, 0.0, 0.06), pallet)
    rows, radius = 5, 0.08
    for row in range(rows):
        count = 7 - row
        for k in range(count):
            x = (k - (count - 1) / 2) * 2 * radius * 1.02
            z = 0.12 + radius + row * radius * 1.75
            r = radius * rng.uniform(0.85, 1.0)
            cylinder(f"log_{row}_{k}", r, 0.5, (x, 0.25, z), bark, vertices=10, axis="y")


main(build, "Log pile", "A pile of logs on a pallet.", placement="site")
