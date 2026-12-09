"""The window kit: a frame with its sill, a sash of a narrow profile with its glass, a handle (journal/D-004,
D-new-asset-library).

The core assembles it for any window: its frame stretched to the opening, its width (`frame`) and the sill's height
kept; one to three sashes within, their profile kept (`profile`), sliding ones overlapping by it, each on its own
track within the frame's depth, the rails drawn then only; each handle at its size on its sash's latch side, at its
middle's height. Each object's role is its name's prefix (`jamb`, `head`, `sill`, `rail`, `sash`, `glass`,
`handle`). Modelled hinged at its -x end, its handle at +x on the +y face it opens towards; the origin on the
floor of the opening (its sill's bottom) at its middle, the window in the x-z plane, its thickness along y.
"""

import os
import sys

sys.dont_write_bytecode = True  # keep assets/src/ free of __pycache__
# The shared code is in `assets/src/_lib`, some folders of categories up.
_here = os.path.dirname(os.path.abspath(__file__))
while not os.path.isdir(os.path.join(_here, "_lib")) and os.path.dirname(_here) != _here:
    _here = os.path.dirname(_here)
sys.path.insert(0, os.path.join(_here, "_lib"))

import h3d_assets  # noqa: E402 (needs the path above)

FRAME_WIDTH = 0.06  # the jambs' and head's face, metres
FRAME_DEPTH = 0.08
SILL_HEIGHT = 0.05
SASH_PROFILE = 0.05  # a sash's face
SASH_DEPTH = 0.06
GLASS_THICKNESS = 0.008
HANDLE_INSET = 0.03  # from the sash's latch edge
RAIL_HEIGHT = 0.012  # a sliding sash's track, on the sill and under the head


def options(parser):
    parser.add_argument("--width", type=float, default=1.0, help="the frame's outer width, metres")
    parser.add_argument("--height", type=float, default=1.2, help="the frame's outer height, metres")


def build(width, height):
    frame = h3d_assets.material("frame", (0.93, 0.93, 0.92), roughness=0.5)
    sash = h3d_assets.material("sash", (0.95, 0.95, 0.94), roughness=0.45)
    glass = h3d_assets.material("glass", (0.55, 0.7, 0.8), roughness=0.05, alpha=0.25)
    handle = h3d_assets.material("handle", (0.75, 0.76, 0.78), roughness=0.25, metallic=1.0)

    half = width / 2
    for side, x in (("left", -half + FRAME_WIDTH / 2), ("right", half - FRAME_WIDTH / 2)):
        h3d_assets.box(f"jamb_{side}", (FRAME_WIDTH, FRAME_DEPTH, height), (x, 0.0, height / 2), frame)
    inner = width - 2 * FRAME_WIDTH
    h3d_assets.box("head", (inner, FRAME_DEPTH, FRAME_WIDTH), (0.0, 0.0, height - FRAME_WIDTH / 2), frame)
    h3d_assets.box("sill", (inner, FRAME_DEPTH, SILL_HEIGHT), (0.0, 0.0, SILL_HEIGHT / 2), frame)
    for side, z in (("bottom", SILL_HEIGHT + RAIL_HEIGHT / 2), ("top", height - FRAME_WIDTH - RAIL_HEIGHT / 2)):
        h3d_assets.box(f"rail_{side}", (inner, FRAME_DEPTH, RAIL_HEIGHT), (0.0, 0.0, z), frame)

    # The sash fills the frame's inside, a ring of its profile around its glass.
    bottom, top = SILL_HEIGHT, height - FRAME_WIDTH
    tall = top - bottom
    middle = (bottom + top) / 2
    left, right = -inner / 2, inner / 2
    for side, x in (("left", left + SASH_PROFILE / 2), ("right", right - SASH_PROFILE / 2)):
        h3d_assets.box(f"sash_{side}", (SASH_PROFILE, SASH_DEPTH, tall), (x, 0.0, middle), sash)
    across = inner - 2 * SASH_PROFILE
    h3d_assets.box("sash_bottom", (across, SASH_DEPTH, SASH_PROFILE), (0.0, 0.0, bottom + SASH_PROFILE / 2), sash)
    h3d_assets.box("sash_top", (across, SASH_DEPTH, SASH_PROFILE), (0.0, 0.0, top - SASH_PROFILE / 2), sash)
    h3d_assets.box(
        "glass",
        (across, GLASS_THICKNESS, tall - 2 * SASH_PROFILE),
        (0.0, 0.0, middle),
        glass,
    )

    grip_x = right - HANDLE_INSET
    face = SASH_DEPTH / 2
    h3d_assets.box("handle_base", (0.03, 0.01, 0.07), (grip_x, face + 0.005, middle), handle)
    h3d_assets.box("handle_grip", (0.02, 0.02, 0.12), (grip_x, face + 0.02, middle - 0.04), handle)


def main():
    args = h3d_assets.arguments("The window kit.", options)
    h3d_assets.build_matched(lambda: build(args.width, args.height))
    h3d_assets.describe("Window", kind="kit", frame=FRAME_WIDTH, profile=SASH_PROFILE)
    h3d_assets.finish(args)


main()
