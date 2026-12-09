"""A sliding gate, 3.5 m wide and 1.6 m high, its leaf of vertical bars on its rail (journal/D-004,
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

from h3d_assets import box, cylinder, main, material  # noqa: E402 (needs the path above)


def build():
    metal = material("metal", (0.12, 0.13, 0.14), roughness=0.5, metallic=1.0)
    rail = material("rail", (0.45, 0.46, 0.48), roughness=0.4, metallic=1.0)
    wheel = material("wheel", (0.3, 0.3, 0.32), roughness=0.5, metallic=1.0)
    width, height = 3.5, 1.6
    box("rail", (width + 0.4, 0.06, 0.03), (0.0, 0.0, 0.015), rail)
    for z in (0.1, height - 0.05):
        box(f"frame_{z:.2f}", (width, 0.05, 0.06), (0.0, 0.0, z), metal)
    for x in (-width / 2 + 0.03, width / 2 - 0.03):
        box(f"frame_side_{x:.2f}", (0.06, 0.05, height - 0.05), (x, 0.0, (height + 0.05) / 2), metal)
    for k in range(28):
        x = -width / 2 + 0.12 + k * (width - 0.24) / 27
        box(f"bar_{k}", (0.02, 0.02, height - 0.15), (x, 0.0, height / 2 + 0.03), metal)
    for i, x in enumerate((-width / 2 + 0.3, width / 2 - 0.3)):
        cylinder(f"wheel_{i}", 0.05, 0.03, (x, 0.015, 0.08), wheel, vertices=16, axis="y")


main(build, "Sliding gate", "A sliding gate, its leaf of vertical bars on its rail.", placement="site")
