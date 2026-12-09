"""A fruit tree, low and wide (an apple's, a cherry's) (journal/D-004, D-new-asset-library): its usual size about 3.9 m
high, 3.7 m by 2.7 m across, as `h3d_trees` says.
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
    bark = h3d_trees.bark((0.35, 0.26, 0.2))
    leaves = h3d_trees.foliage((0.3, 0.5, 0.18))
    h3d_trees.cone("bark_trunk", (0.0, 0.0, 0.0), 1.4, 0.12, 0.09, bark)
    for i, (x, y) in enumerate(((1.0, 0.0), (-0.5, 0.86), (-0.5, -0.86))):
        h3d_trees.cone(f"bark_branch_{i}", (0.0, 0.0, 1.2), 1.4, 0.07, 0.03, bark, vertices=6, tilt=(-y * 0.7, x * 0.7))
    h3d_trees.crown("foliage", (0.0, 0.0, 2.8), (1.5, 1.5, 0.9), 9, 0.7, leaves, random_source, squash=0.8)


h3d_trees.main(__file__, build, "Fruit tree", "A fruit tree, low and wide (an apple's, a cherry's).")
