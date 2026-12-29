# Copilot Instructions

## Build, test, and lint commands

- Run the app locally only with explicit non-GUI arguments: `cargo run --locked -p brot3-ui --bin brot3 -- <arguments>`. Do not run the app without arguments, as that opens GUI mode. This restriction applies to any direct invocation of the brot3 binary, including in scripts and CI steps
  - For headless render mode, pass at minimum `--input <state_file> --output <output.png>`. Example: `cargo run --locked -p brot3-ui --bin brot3 -- --input state.json --output out.png`.
  - Example state files can be found in the `data/` directory.
- Build the release binary with `cargo build --locked --release -p brot3-ui --bin brot3`.
- `cargo xtask ...` is available via the alias in `.cargo/config.toml`. Do not concern yourself with these unless explicitly asked to.

### Running tests

#### Prerequisites check

- Run `cargo nextest --version`

#### Running with nextest (only if prerequisites check passes)

- Run the engine/unit-test suite with `cargo nextest run -p brot3-lib`.
- Run a single lib test with `cargo nextest run -p brot3-lib 'test(~round_trip_basic)'` (replace `round_trip_basic` with a nextest filter expression such as `test(~substring)` or `test(/regex/)`; see `cargo nextest run --help` for filter syntax).

#### Running with cargo test (ignore unless prerequisites check fails)

- Run the engine/unit-test suite with `cargo test -p brot3-lib`.
- Run a single lib test with `cargo test -p brot3-lib round_trip_basic`.

#### Test coverage

Coverage is tracked for `brot3-lib`.
If `cargo llvm-cov` is not installed and the user explicitly asks you to install missing tools, install it with `cargo install cargo-llvm-cov` first.

Use the `scripts/coverage` script when running inside the repo locally.

Use `cargo llvm-cov -p brot3-lib --all-features --doctests --lcov --output-path lcov.info --locked` only when the script is unavailable or when you need a specific output path.

#### Tests in the UI crate

The UI GPU correctness tests run locally with `cargo test -p brot3-ui --test compute_shader merged_`. They require a GPU with immediate constants support and skip their GPU work when `CI=true`.

The compute-shader performance test remains ignored: `cargo test -p brot3-ui --test compute_shader -- --ignored`.

### Linter checks

`scripts/pre-commit` is the local hook and runs `dprint check`, `typos`, and `cargo fmt --check` on staged files. If `dprint` or `typos` are not installed and the user explicitly asks you to install missing tools, install them with `cargo install dprint` and `cargo install typos-cli` before running the hook or the CI lint checks.

Run all CI lint commands in the order listed below. All are blocking failures. Stop at the first non-zero exit code, report the failing command and its output, and do not run subsequent commands. A command is a blocking failure only when it is installed and exits non-zero. Missing-tool exits are handled separately per the missing-tool instructions above.

If `cargo-machete`, `cargo-shear` or `cargo-deny` are not installed and the user explicitly asks you to install missing tools, install them with `cargo install dprint` and `cargo install typos-cli` before running the hook or the CI lint checks.

#### Formatting and style
- `cargo fmt --all -- --check`
- `dprint check --list-different`
- `typos`

#### Clippy
- `cargo clippy --locked --no-deps -p brot3-lib -p brot3-ui --no-default-features`
- `cargo clippy --locked --no-deps -p brot3-lib -p brot3-ui -F ui -F hot-reload-shader`

#### Unused dependencies

- `cargo +stable machete --with-metadata`
- `cargo +stable shear --locked`

#### License compliance, security advisories, other crate-level policy decisions (requires cargo-deny to be installed)

- `cargo deny check`

Treat all `cargo deny check` output as a blocking failure regardless of whether it is reported as an error or warning. Do not suggest adding deny exceptions without user confirmation.
