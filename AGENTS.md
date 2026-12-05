# Repository Guidelines

## Project Structure

Juniboot is a Stardew Valley 1.6 launcher and mod loader. The Rust CLI starts in `src/main.rs`. Package discovery and dependency resolution live in `src/mods.rs` and `src/mods/`. Tauri commands live in `src/desktop/`, with plain HTML, CSS, and JavaScript in `ui/`, launcher art in `ui/assets/`, and app icons in `icons/`.

The .NET 6 projects in `bridge/`, `control/`, and `baker/` handle runtime loading, in-game controls, and local game builds. `examples/Hello/` is an importable sample mod. Rust integration tests live in `tests/`. See `docs/` for build, modding, and troubleshooting guides.

## Build and Development

Run commands from the project root. Desktop builds require Rust, Tauri's OS prerequisites, and a .NET SDK that targets `net6.0`. Set `JUNIBOOT_GAME_DIR` to use local game assemblies. Otherwise, the desktop build downloads pinned reference assemblies with `curl`.

- `cargo build --locked --release` builds the CLI.
- `cargo run --release --features desktop,custom-protocol` launches the desktop app.
- `dotnet build examples/Hello/Hello.csproj -c Release` builds the sample mod.

## Coding Style

Use four spaces in Rust and C# and two in HTML, CSS, and JavaScript. Follow the surrounding naming conventions, including Rust `snake_case` functions, C# `PascalCase` methods, and JavaScript `camelCase` identifiers. Check Rust formatting with `cargo fmt -- --check` and lint with `cargo clippy --locked --features desktop,custom-protocol -- -D warnings`.

## Testing

Run `cargo test --locked` for the core suite and add `--features desktop,custom-protocol` to include desktop tests. Put Rust unit tests beside their code and use descriptive `snake_case` names. Follow `tests/scan.rs` for CLI tests with temporary package fixtures. For launch or in-game changes, smoke-test the Hello mod in a disposable profile. Keep generated game copies and save data local.

## Commits and Pull Requests

Git history is unavailable in this checkout. Use short, imperative commit subjects such as `Fix modpack ZIP import`. In pull requests, summarize the behavior change, link the relevant issue if one exists, list the checks you ran, and include screenshots for visible changes.
