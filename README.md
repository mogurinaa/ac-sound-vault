# ac_sound_extractor

Collects the sound files of every Assetto Corsa car (`content/cars/<car>/sfx`)
into ONE flat folder. Files are only copied, never decoded. Std-only, no
external dependencies.

## Crates

- `ac-locator` - autodetects the AC folder (Steam registry, `libraryfolders.vdf`, default paths on all drives).
- `ac-scan` - lists cars that have an `sfx` folder and their files (`Car`, `SfxFile`).
- `ac-extract` - copy engine with `ProgressSink` and an `AtomicBool` cancel flag, returns a `Report`.
- `ac-cli` - binary `ac-extract`.

## Output naming

Everything lands directly in `<out>/`. A file is named `<car>__<file>` unless
its name already starts with the car name; remaining collisions get `_2`, `_3`.
Existing files are never overwritten (same name and size is skipped) unless
`--overwrite` is given.

## Usage

```
cargo run -p ac-cli -- --list
cargo run -p ac-cli -- --out D:\ac_sounds --all
cargo run -p ac-cli -- --out D:\ac_sounds --car ks_ferrari_488_gtb --car abarth500
cargo run -p ac-cli -- --ac-path "D:\SteamLibrary" --list
```

`--all` or at least one `--car` is required for extraction.

## Development

```
cargo build --workspace
cargo test --workspace
cargo clippy --workspace
```
