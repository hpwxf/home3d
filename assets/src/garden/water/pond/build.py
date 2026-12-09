"""A garden pond (journal/D-004, D-new-asset-library): its water level with the ground in an irregular outline of about
3 by 2 m, stones along its edge, clumps of reeds on its back half, its front (-y) clear; its box, stones and reeds
included, about 3.5 by 2.5 by 1.2 m. An object stands on its box's bottom, so water below the ground cannot be
drawn: the water lies at it. Placed, the core scales it onto its object's box.
"""

import math
import os
import random
import sys

sys.dont_write_bytecode = True  # keep assets/src/ free of __pycache__
# The shared code is in `assets/src/_lib`, some folders of categories up.
_here = os.path.dirname(os.path.abspath(__file__))
while not os.path.isdir(os.path.join(_here, "_lib")) and os.path.dirname(_here) != _here:
    _here = os.path.dirname(_here)
sys.path.insert(0, os.path.join(_here, "_lib"))

from h3d_assets import bevel, box, cylinder, main, material, slab  # noqa: E402 (needs the path above)


def build():
    water = material("water", (0.2, 0.32, 0.22), roughness=0.05, alpha=0.85)
    stone = material("stone", (0.55, 0.53, 0.5), roughness=0.9)
    reed = material("reeds", (0.42, 0.5, 0.25), roughness=0.8)
    rng = random.Random("pond")
    # An outline of a slightly irregular ellipse, 3 by 2 m.
    outline = []
    for i in range(24):
        angle = i * 2 * math.pi / 24
        reach = 1.0 + 0.08 * math.sin(3 * angle) + rng.uniform(-0.04, 0.04)
        outline.append((1.5 * reach * math.cos(angle), 1.0 * reach * math.sin(angle)))
    slab("water", outline, 0.005, 0.015, water)
    for i, (x, y) in enumerate(outline):
        size = rng.uniform(0.18, 0.28)
        bevel(box(f"stone_{i}", (size, size * 0.8, 0.08), (x * 1.04, y * 1.06, 0.04), stone), 0.02)
    # Clumps of reeds on its back half, its front (-y) clear: the way to the water.
    for i in range(10):
        angle = math.pi * (0.1 + 0.8 * i / 9) + rng.uniform(-0.05, 0.05)
        cx, cy = 1.7 * math.cos(angle), 1.15 * math.sin(angle)
        for j in range(5):
            tall = rng.uniform(0.6, 1.2)
            base = (cx + rng.uniform(-0.12, 0.12), cy + rng.uniform(-0.12, 0.12), 0.0)
            cylinder(f"reed_{i}_{j}", 0.015, tall, base, reed, vertices=5)


main(
    build,
    "Pond",
    "A garden pond, its water level with the ground, stones along its edge, reeds on its back half.",
    placement="site",
)
