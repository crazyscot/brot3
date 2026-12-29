# AGENTS.md

## Project Overview

Fractal explorer and toolkit for the Mandelbrot set and related algorithms, offering:
- Interactive GUI mode
- Command-line rendering. Fractal parameters may be specified on the command line, or using a save file. If both command-line arguments and a save file specify the same fractal parameter, the command-line value takes precedence. If the save file cannot be parsed, report an error and exit without rendering.

This software is written in Rust. Part of it is a GPU shader, written in wgsl.
(The shader code used to be written in rust-gpu.)

The shader WGSL has many possible flavours, assembled on demand from a series of fragments and loaded dynamically for efficiency.
Each fragment in the final WGSL serves a separate purpose (fractal algorithm, colouring algorithm, and more).

### Crate structure

- idl (`brot3-idl`): Data definitions shared between Rust and WGSL
- lib (`brot3-lib`): Fractal implementations. This crate includes all the WGSL code fragments that don't live in idl.
- ui (`brot3-ui`): GUI and command-line interface
- easy-shader-runner: Framework for running shader with winit/egui/wgpu (includes a lot of SPIR-V specific logic that is no longer used)
- xtask: Miscellaneous build helpers

`brot3-ui` has two top-level execution paths in `ui/src/lib.rs`: GUI mode and headless render mode. GUI mode instantiates `controller::Controller`, which derives `FragmentConstants` from `UiState` each frame and hands them to `easy-shader-runner`; headless mode builds a `UiState` from command-line arguments and/or a saved `UiState` (command-line values take precedence), computes perturbation reference points when the resulting `UiState` has perturbation enabled and no stored reference point is present, renders via CPU or compute shader, and writes a PNG.

### Save file formats

- JSON: serialized form of `UiStateSaveFile`
- PNG with an embedded text chunk named `uistate`

## Code style

- Rust source files must be formatted using `rustfmt` or `cargo fmt`.
- TOML, YAML and various markup format files must be formatted using `dprint fmt`.
- Typo checks are performed by `typos`.

These are enforced by the pre-commit hook, which is `scripts/pre-commit`.

## Code standards

Code in `brot3-lib` is generally expected to have unit tests.
All unit tests must pass (`cargo nextest run`).

Coverage tracking is enabled but not enforced. `scripts/coverage` runs coverage analysis.

CI performs a more thorough set of checks including `cargo shear`, `cargo machete` and `cargo deny`.

### Key conventions

- Treat `brot3_lib::ui::UiState` as the canonical saveable/user-facing state. The JSON save format is `UiStateSaveFile`, and PNG exports embed the same state in a `uistate` text chunk so `UiState::load_magic` can load either JSON files or PNGs with embedded state.
- When adding data that both the UI and shader need, prefer to extend the shared types instead of creating parallel UI-only representations. If a UI-only representation is required, state the reason in the response and do not implement it unless the user explicitly approves.
- Tests are concentrated in `brot3-lib`. If you change engine logic, shared data layouts, zoom/state serialization, or colour math, add or update lib tests rather than relying on UI coverage.
