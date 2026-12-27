# Lumen3D

Turn course notes, papers and datasets into interactive 3D lessons. Drop in a PDF, Markdown notes or a CSV and
Lumen3D builds a session you can explore: swing the pendulum the notes describe, change the slit spacing and
watch the fringes move, fly through a dataset. Every number links back to the passage it came from. It runs
offline as one native Rust app; no AI service is needed.

| Pendulum notes | Double-slit notes |
|---|---|
| ![A pendulum built from course notes, with length and gravity sliders](docs/images/demo-1.png) | ![Interference fringes built from notes on Young's experiment](docs/images/demo-2.png) |
| **An earthquake table (CSV)** | **Any other document** |
| ![USGS earthquakes as a 3D data landscape](docs/images/demo-3.png) | ![A concept map of an article on the history of physics](docs/images/demo-4.png) |

## Status

Early development. Milestone 1 of 4 (the offline MVP) is complete:

- **Documents in:** Markdown, PDF with a text layer (maths rebuilt from the page layout) and CSV.
- **Four kinds of session:** mechanics (projectiles, springs, pendulums, collisions), waves and optics
  (standing waves, interference, refraction), data landscapes and equation surfaces, and a Concept Map for
  anything else. When the choice is unclear, you pick.
- **Interaction:** orbit, pan, zoom, drag, throw, a timeline you can scrub, guided steps, "Why?" on any
  element with its source passage, screenshots, and a keyboard equivalent for every action.
- **Physics** from `lumen-sim`, checked against closed-form answers ([status by domain](crates/lumen-sim/README.md)).
- **Measured** on 70 openly licensed documents ([corpus](corpus/README.md)): the right kind of session for 98% of
  the development set and 75% of 20 held-out papers; cited passages correct for 99% (Markdown), 95% (PDF) and
  100% (CSV) of sampled citations. See the [latest report](corpus/eval-report.md).

In progress (milestone 2): the agent interface (MCP server, CLI and Rust SDK; see below). Then more session types, and narrated video export of a guided lesson. The full
plan is in [PRD-2.md](PRD-2.md).

## Try it

You need a recent stable [Rust](https://rustup.rs) toolchain.

```sh
cargo run --release -p lumen-app                              # the built-in sandbox
cargo run --release -p lumen-app -- examples/pendulum-notes.md  # notes become a session
cargo run --release -p lumen-app -- examples/planets.csv        # a table becomes a data landscape
```

Inside the app, Open… (Cmd/Ctrl+O) or dropping a file on the window opens another document.

```sh
cargo test --workspace                                         # tests
corpus/tools/fetch_all.sh && cargo test --release -p lumen-gen corpus_eval -- --ignored --nocapture
```

## For AI agents (MCP)

`lumen serve --stdio` exposes Lumen as an MCP server: agents can ingest documents, build and drive sessions,
read their state and capture images, all under default-deny grants. See [docs/mcp.md](docs/mcp.md).

## Pilot: looking for physics instructors

We are looking for an instructor of an **introductory mechanics** course (first-year university or senior high
school) to try Lumen3D with their students. See [docs/pilot.md](docs/pilot.md).

## Contributing

Issues and pull requests are welcome. Please run `cargo test --workspace` and
`cargo clippy --workspace --all-targets -- -D warnings` before sending a change.

## License

Lumen3D is licensed under either of [Apache License 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT), at your
option. Unless you state otherwise, any contribution you submit for inclusion is dual licensed the same way.

The evaluation documents in `corpus/docs` are third-party works under their own licences (Wikipedia text under
CC BY-SA 4.0, arXiv papers under CC BY, CC BY-SA or CC0, public-domain US government data); see
[corpus/README.md](corpus/README.md) for sources and attribution.
