"""A shrub, a round bush (journal/D-004, D-new-asset-library): its usual size about 1.1 m high and 1.3 m across, as
`h3d_trees` says.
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
    leaves = h3d_trees.foliage((0.24, 0.44, 0.2))
    h3d_trees.crown("foliage", (0.0, 0.0, 0.75), (0.45, 0.45, 0.4), 6, 0.4, leaves, random_source)


h3d_trees.main(__file__, build, "Shrub", "A shrub, a round bush.")
