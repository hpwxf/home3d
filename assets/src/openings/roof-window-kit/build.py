"""The roof window kit: a skylight's frame through the roof and its sash, clad on top, glazed, a handle bar along
its top (journal/D-004, D-011).

The core assembles it for a window on a roof's slope, to its size: its frame stretched to the window's outline, its
width (`frame`) and its bottom's kept; its sash within, its profile kept (`profile`); the handle bar, a part of the
sash, along its top rail. Each object's role is its name's prefix (`jamb`, `head`, `sill`, `sash`, `glass`). Modelled
as a window is: in the x-z plane, its z up the slope, its thickness along y, its +y face out of the roof, y = 0 on
the roof's top face, the frame reaching down into the roof's thickness; the origin at the middle of its bottom edge.
A generic design: a centre-pivot or top-hung skylight's look, closed, a wooden lining and grey metal cladding.
`--width` and `--height` are the frame's, in metres (a common size: 0.78 x 1.18).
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

FRAME_WIDTH = 0.07  # the frame's face, all round, metres
FRAME_DEPTH = 0.16  # how far the frame reaches into the roof, under its top face
CLADDING = 0.03  # how far the cladding stands over the roof's top face
SASH_PROFILE = 0.06
SASH_DEPTH = 0.08  # the sash's lining, under its cladding
GLASS_THICKNESS = 0.024  # a double glazing


def options(parser):
    parser.add_argument("--width", type=float, default=0.78, help="the frame's outer width, metres")
    parser.add_argument("--height", type=float, default=1.18, help="the frame's outer length up the slope, metres")


def ring(prefix, width, height, bottom, band, depth, y, mat):
    """Four boxes around a rectangle `width` by `height` from `bottom`, each `band` wide and `depth` deep around
    `y`: `<prefix>_left`, `_right`, `_top`, `_bottom`; for the frame, `jamb_`, `head` and `sill_` named by the
    caller."""
    names = prefix if isinstance(prefix, dict) else {k: f"{prefix}_{k}" for k in ("left", "right", "top", "bottom")}
    half = width / 2
    middle = bottom + height / 2
    for side, x in (("left", -half + band / 2), ("right", half - band / 2)):
        h3d_assets.box(names[side], (band, depth, height), (x, y, middle), mat)
    across = width - 2 * band
    h3d_assets.box(names["top"], (across, depth, band), (0.0, y, bottom + height - band / 2), mat)
    h3d_assets.box(names["bottom"], (across, depth, band), (0.0, y, bottom + band / 2), mat)


def build(width, height):
    lining = h3d_assets.material("frame", (0.86, 0.74, 0.55), roughness=0.55)
    cladding = h3d_assets.material("cladding", (0.24, 0.25, 0.27), roughness=0.45, metallic=0.6)
    sash = h3d_assets.material("sash", (0.86, 0.74, 0.55), roughness=0.5)
    glass = h3d_assets.material("glass", (0.55, 0.7, 0.8), roughness=0.05, alpha=0.25)
    handle = h3d_assets.material("handle", (0.75, 0.76, 0.78), roughness=0.25, metallic=1.0)

    # The frame: its lining through the roof, under the top face; its cladding over it.
    ring(
        {"left": "jamb_left", "right": "jamb_right", "top": "head", "bottom": "sill"},
        width,
        height,
        0.0,
        FRAME_WIDTH,
        FRAME_DEPTH,
        -FRAME_DEPTH / 2,
        lining,
    )
    ring(
        {"left": "jamb_cover_left", "right": "jamb_cover_right", "top": "head_cover", "bottom": "sill_cover"},
        width,
        height,
        0.0,
        FRAME_WIDTH,
        CLADDING,
        CLADDING / 2,
        cladding,
    )

    # The sash within, its lining under the roof's face, its cladding standing over it as the frame's does.
    inner_width = width - 2 * FRAME_WIDTH
    inner_height = height - 2 * FRAME_WIDTH
    ring("sash", inner_width, inner_height, FRAME_WIDTH, SASH_PROFILE, SASH_DEPTH, -SASH_DEPTH / 2, sash)
    ring("sash_cover", inner_width, inner_height, FRAME_WIDTH, SASH_PROFILE, CLADDING, CLADDING / 2, cladding)
    h3d_assets.box(
        "glass",
        (inner_width - 2 * SASH_PROFILE, GLASS_THICKNESS, inner_height - 2 * SASH_PROFILE),
        (0.0, 0.0, FRAME_WIDTH + inner_height / 2),
        glass,
    )
    # The handle bar under the sash's top rail, inside, within its profile.
    top = FRAME_WIDTH + inner_height
    h3d_assets.box(
        "sash_handle",
        (inner_width * 0.6, 0.02, 0.025),
        (0.0, -SASH_DEPTH - 0.01, top - SASH_PROFILE / 2),
        handle,
    )


def main():
    args = h3d_assets.arguments("The roof window kit.", options)
    h3d_assets.build_matched(lambda: build(args.width, args.height))
    h3d_assets.describe("Roof window", kind="kit", frame=FRAME_WIDTH, profile=SASH_PROFILE)
    h3d_assets.finish(args)


main()
