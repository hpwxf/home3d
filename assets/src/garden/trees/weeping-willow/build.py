"""A weeping willow, curtains of leaves hanging from its crown nearly to the ground (journal/D-004,
D-new-asset-library): its usual size about 9.5 m high and 8.5 m across, as `h3d_trees` says.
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
    bark = h3d_trees.bark((0.36, 0.3, 0.22))
    leaves = h3d_trees.foliage((0.45, 0.58, 0.22))
    h3d_trees.cone("bark_trunk", (0.0, 0.0, 0.0), 4.5, 0.45, 0.3, bark, vertices=10)
    h3d_trees.crown("foliage", (0.0, 0.0, 7.5), (3.2, 3.2, 1.6), 9, 1.6, leaves, random_source, squash=0.7)
    # Curtains hanging from the crown's rim to about 0.3 m above the ground: tall, narrow lumps, in two rings.
    for ring, (reach, top, count) in enumerate(((3.6, 7.2, 12), (2.6, 6.2, 8))):
        for i in range(count):
            angle = (i + 0.5 * ring) * 2 * math.pi / count + random_source.uniform(-0.08, 0.08)
            length = top - random_source.uniform(0.2, 0.6)
            centre = (reach * math.cos(angle), reach * math.sin(angle), top - length / 2)
            h3d_trees.blob(
                f"foliage_curtain_{ring}_{i}",
                centre,
                0.75,
                leaves,
                random_source,
                squash=length / 1.5,
                lumps=0.22,
            )


h3d_trees.main(
    __file__,
    build,
    "Weeping willow",
    "A weeping willow, curtains of leaves hanging from its crown nearly to the ground.",
)
