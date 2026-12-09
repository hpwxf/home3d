"""A stretch of hedge, its box stretched to the hedge's length; long, its lumps stretch with it (journal/D-004, D-new-
asset-library): its usual size about 1.6 m long, 0.8 m thick and 1.9 m high, as `h3d_trees` says.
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
    leaves = h3d_trees.foliage((0.17, 0.35, 0.14))
    for i in range(5):
        x = -0.4 + i * 0.2
        for j, z in enumerate((0.45, 1.1, 1.5)):
            radius = 0.42 if z < 1.4 else 0.36
            h3d_trees.blob(f"foliage_{i}_{j}", (x, 0.0, z), radius, leaves, random_source, squash=1.0, lumps=0.12)


h3d_trees.main(
    __file__,
    build,
    "Hedge",
    "A stretch of hedge, its box stretched to the hedge's length; long, its lumps stretch with it.",
    symbol="box",
)
