"""A two-leaf swing gate, 3 m wide and 1.6 m high, its posts and its leaves of vertical bars (journal/D-004,
D-new-asset-library): placed, the core scales it onto its object's box, its front facing -y.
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
    metal = material("metal", (0.12, 0.13, 0.14), roughness=0.5, metallic=1.0)
    width, height, post = 3.0, 1.6, 0.12
    for i, x in enumerate((-width / 2 - post / 2, width / 2 + post / 2)):
        box(f"post_{i}", (post, post, height + 0.1), (x, 0.0, (height + 0.1) / 2), metal)
    leaf = width / 2
    for i, side in enumerate((-1.0, 1.0)):
        centre = side * leaf / 2
        for z in (0.1, height - 0.05):
            box(f"rail_{i}_{z:.2f}", (leaf - 0.02, 0.04, 0.05), (centre, 0.0, z), metal)
        # A stile at each of the leaf's edges: two leaves, not one panel.
        for k, x in enumerate((centre - leaf / 2 + 0.03, centre + leaf / 2 - 0.03)):
            box(f"stile_{i}_{k}", (0.04, 0.04, height - 0.05), (x, 0.0, (height + 0.05) / 2), metal)
        for k in range(12):
            x = centre - leaf / 2 + 0.06 + k * (leaf - 0.12) / 11
            box(f"bar_{i}_{k}", (0.02, 0.02, height - 0.1), (x, 0.0, height / 2 + 0.03), metal)


main(build, "Swing gate", "A two-leaf swing gate, its posts and its leaves of vertical bars.", placement="site")
