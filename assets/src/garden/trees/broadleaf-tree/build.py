"""A broadleaf tree, its crown rounded (an oak's, a lime's) (journal/D-004, D-new-asset-library): its usual size about
7.7 m high and 6.2 m across, as `h3d_trees` says.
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
    bark = h3d_trees.bark()
    leaves = h3d_trees.foliage((0.22, 0.42, 0.16))
    h3d_trees.cone("bark_trunk", (0.0, 0.0, 0.0), 3.6, 0.28, 0.18, bark)
    for i, (x, y) in enumerate(((1.0, 0.3), (-0.8, 0.6), (0.1, -1.0))):
        h3d_trees.cone(f"bark_branch_{i}", (0.0, 0.0, 2.4), 2.0, 0.11, 0.05, bark, vertices=6, tilt=(-y * 0.6, x * 0.6))
    h3d_trees.crown("foliage", (0.0, 0.0, 5.0), (2.5, 2.5, 1.9), 14, 1.35, leaves, random_source)


h3d_trees.main(__file__, build, "Broadleaf tree", "A broadleaf tree, its crown rounded (an oak's, a lime's).")
