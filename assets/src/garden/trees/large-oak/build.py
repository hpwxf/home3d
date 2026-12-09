"""A large oak, its crown wide and spreading on heavy boughs (journal/D-004, D-new-asset-library): its usual size about
13.9 m high and 14 m across, as `h3d_trees` says.
"""

import math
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
    bark = h3d_trees.bark((0.29, 0.22, 0.16))
    leaves = h3d_trees.foliage((0.2, 0.36, 0.13))
    h3d_trees.cone("bark_trunk", (0.0, 0.0, 0.0), 6.0, 0.6, 0.4, bark, vertices=10)
    for i in range(6):
        angle = i * 1.047 + 0.3
        lean = 0.9 * random_source.uniform(0.7, 1.0)
        tilt = (-lean * math.sin(angle), lean * math.cos(angle))
        h3d_trees.cone(f"bark_bough_{i}", (0.0, 0.0, 4.5), 5.0, 0.25, 0.08, bark, vertices=6, tilt=tilt)
    h3d_trees.crown("foliage", (0.0, 0.0, 9.5), (6.0, 6.0, 3.6), 24, 2.0, leaves, random_source, squash=0.75)


h3d_trees.main(__file__, build, "Large oak", "A large oak, its crown wide and spreading on heavy boughs.")
