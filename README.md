# ac_sound_extractor

Packs the sounds of your MODDED Assetto Corsa cars (`content/cars/<car>/sfx`)
into ONE small archive (RAR via WinRAR when found, otherwise a built-in 7z
encoder, so no WinRAR/7-Zip install is needed). Stock cars are ignored.

## Crates

- `ac-locator` - autodetects the AC folder.
- `ac-scan` - lists cars with an `sfx` folder (`Car`, `SfxFile`).
- `ac-ignore` - stock-car ignore list: embedded snapshot of 180 stock ids, user overrides in `%APPDATA%\ac-sound-vault\` (`ignore_overrides.txt` with `+car`/`-car` lines, `snapshot.txt` replaces the embedded baseline).
- `ac-extract` - flat copy engine (also used for staging).
- `ac-pack` - stages files flat in a temp dir, compresses to one archive (`Packer`: `RarPacker` runs `Rar.exe a -m5 -md64m -s -ma5`, `SevenZPacker` is pure Rust LZMA2 level 9, solid), always cleans up, never overwrites unless asked.
- `ac-cli` - binary `ac-extract`. `ac-gui` - binary `ac-sound-vault` (single self-contained exe, static CRT).

Files are stored as `<car>__<file>` unless the name already starts with the car name.

## CLI

```
cargo run -p ac-cli -- --list                       # modded cars only
cargo run -p ac-cli -- --all --pack mods.rar        # extension picks rar / 7z
cargo run -p ac-cli -- --car mycar --pack mods.7z --format 7z
cargo run -p ac-cli -- --include-ignored --car abarth500 --pack t.rar --rar-path "C:\Program Files\WinRAR"
cargo run -p ac-cli -- --all --out D:\ac_sounds    # plain flat copy, no archive
```

`--format auto` (default) uses RAR when `Rar.exe` is found, else 7z.

## Development

```
cargo build --workspace
cargo test --workspace
cargo clippy --workspace
```
