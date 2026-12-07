# home3d

A 3D modelling tool for a house or a flat, written in Rust, for a desktop computer and a tablet (iPad first),
running in the browser through WebAssembly.

Goals: plan and 3D views in the spirit of *Live Home 3D*, with an importer for its `.lhzd` projects; printable 2D
plans, elevations and sections (PDF, SVG, DXF); technical networks (electricity, water, telecom, drainage…); notes
located in space, with photos.

## Status

Step 0, foundation: an empty application (3D and plan views, no model yet). See [`PLAN.md`](PLAN.md) for the
progress and [`journal/`](journal/README.md) for the decisions.

## Running it

```sh
cargo run -p h3d-app        # native window
cargo xtask serve           # browser build, served on the local network (open the printed address on a tablet)
cargo run -p h3d-cli -- import house.lhzd --svg svg   # a Live Home 3D project into house.h3d, with drawings to check
cargo run -p h3d-cli -- --help
```

The browser build needs the `wasm-bindgen` CLI at the version `Cargo.lock` pins; `cargo xtask web` says which.

## Contributing

Read [`AGENTS.md`](AGENTS.md) first: it holds the rules for every contributor, human or agent. The repository uses
[`jj`](https://github.com/jj-vcs/jj) colocated with git; plain git works too.

## Licence

Licensed under either of

* Apache License, Version 2.0 ([`LICENSE-APACHE`](LICENSE-APACHE))
* MIT license ([`LICENSE-MIT`](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as
defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
