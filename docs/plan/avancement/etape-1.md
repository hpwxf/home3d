# Step 1 — the model and the Live Home 3D import (2026-12-07 →)

Plan: [etape-1-model-and-import.md](../etape-1-model-and-import.md).

## Done

| Lot | Change | Content |
|---|---|---|
| 1a — domain model | its own change | D-005 adopted: levels (site, storeys) of parametric elements, joins and areas derived, rooms as polygons (the user's choice), imported roof faces kept until we generate roofs, UUIDs kept from LH3D, `h3d-core` and `h3d-lh3d`; glossary terms added |

## Measured

* On the user's project (values kept out of the repository): the area of a room's floor polygon equals the one LH3D
  displays; roof pitches are stored as cotangents (a face tilted by 10° has 5.671 in its side's attributes).
