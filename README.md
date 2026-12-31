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

Milestones 0 to 3 are complete, and milestone 4 (v1.0) is nearly done. The plan and its acceptance criteria are in
[PRD-3.md](PRD-3.md).

- **Documents in:** Markdown, PDF (maths rebuilt from the page layout; scans read by OCR when tesseract is
  installed), CSV, LaTeX, HTML, JSON, Jupyter notebooks, Word (.docx, equations included), PowerPoint (.pptx) and
  Parquet.
- **Ten kinds of session:** mechanics, waves and optics, electromagnetism, gases and heat, circuits, reaction
  kinetics, quantum, data landscapes, equations from the document running as a simulation, and a Concept Map for
  anything else. When the choice is unclear, you pick.
- **Learning:** guided steps, quizzes and predict-then-reveal practicals, a ruler, protractor and stopwatch,
  "change X, watch Y" graphs, "Why?" on any element with its source passage, a library with progress, and a
  session editor where you correct what was extracted.
- **Sharing:** narrated, captioned MP4 export of a guided lesson (with ffmpeg), and signed `.lumen` bundles that
  open in a restricted mode unless you trust their author.
- **Accessibility:** a keyboard path for every action, touch, a Scene Description for screen readers (tested with
  VoiceOver), adjustable text, high contrast, reduced motion, and an English or Spanish interface.
- **Physics** from `lumen-sim`, checked against closed-form answers ([status by domain](crates/lumen-sim/README.md)).
- **Measured** on 293 openly licensed documents ([corpus](corpus/README.md)): every one becomes a working session;
  on 185 held-out documents labelled before their first run, the right kind of session for 94% and selector
  precision 93%, with numbered PDF equations found at F1 0.82. See the [latest report](corpus/eval-report.md).
  Performance is in [docs/benchmarks.md](docs/benchmarks.md).

Still open for v1.0: code-signed installers, a screen-reader run with NVDA on Windows, and the classroom pilot.

## Try it

You need a recent stable [Rust](https://rustup.rs) toolchain.

```sh
cargo run --release -p lumen-app                              # the built-in sandbox
cargo run --release -p lumen-app -- examples/pendulum-notes.md  # notes become a session
cargo run --release -p lumen-app -- examples/planets.csv        # a table becomes a data landscape
```

Inside the app, Open… (Cmd/Ctrl+O) or dropping a file on the window opens another document.

Installers for Windows, macOS and Linux are built by the release workflow ([packaging/README.md](packaging/README.md));
they are not code-signed yet.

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
