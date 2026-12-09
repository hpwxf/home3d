"""A conifer, a fir's cone of tiers (journal/D-004, D-new-asset-library): its usual size about 12 m high and 5 m
across, as `h3d_trees` says.
"""

import os
import sys

sys.dont_write_bytecode = True  # keep assets/src/ free of __pycache__
# The shared code is in `assets/src/_lib`, some folders of categories up.
_here = os.path.dirname(os.path.abspath(__file__))
while not os.path.isdir(os.path.join(_here, "_lib")) and os.path.dirname(_here) != _here:
    _here = os.path.dirname(_here)
sys.path.insert(0, os.path.join(_here, "_lib"))

import h3d_trees  # noqa: E402 (needs the path above)


def build(random_source):
    bark = h3d_trees.bark((0.3, 0.22, 0.15))
    needles = h3d_trees.foliage((0.1, 0.27, 0.15))
    h3d_trees.cone("bark_trunk", (0.0, 0.0, 0.0), 3.0, 0.25, 0.2, bark)
    tiers = 6
    for i in range(tiers):
        base = 1.5 + i * 1.65
        radius = 2.5 * (1.0 - i / (tiers + 0.5))
        tilt = (random_source.uniform(-0.03, 0.03), random_source.uniform(-0.03, 0.03))
        height = 3.0 - i * 0.15
        h3d_trees.cone(f"foliage_tier_{i}", (0.0, 0.0, base), height, radius, 0.05, needles, vertices=10, tilt=tilt)


h3d_trees.main(__file__, build, "Conifer", "A conifer, a fir's cone of tiers.")
