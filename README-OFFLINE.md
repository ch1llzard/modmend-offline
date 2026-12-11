# ModMend Offline CLI

Offline command-line version of [ModMend](https://github.com/ddyfad/rivals-modfix) / the tool at https://mrm.dafyddjon.es

Fixes Marvel Rivals skin/UI mods that crash a few seconds after launch because their material instances still use the pre-Oct 30 2026 property layout.

Everything runs locally. No files leave your PC.

## Requirements

- [Rust](https://rustup.rs/) (stable, 1.70+)
- Windows 10/11 (or Linux/macOS)

## Build (one time)

```bat
cd modfix\rivals-modfix
cargo build --release
```

The binary appears at:

```
target\release\rivals-modfix.exe
```

Copy it somewhere convenient (e.g. a tools folder or the same folder as your ~mods).

## Usage

```bat
rivals-modfix.exe "C:\Path\To\MarvelRivals\MarvelGame\Marvel\Content\Paks\~mods"
```

### Options

| Flag        | Meaning |
|-------------|---------|
| `--check`   | Only list which mods need fixing. Does not write anything. |
| `--in-place`| Overwrite the original files (creates `.bak` backups first). |
| `-h` / `--help` | Show help. |

**Default behaviour** (no flags): writes fixed copies next to the originals with a `-fixed` suffix:

```
SomeSkin_P.utoc  →  SomeSkin_P-fixed.utoc
SomeSkin_P.ucas  →  SomeSkin_P-fixed.ucas
```

Keep the originals until you confirm the game runs. Then replace them (or delete the originals and rename the fixed ones).

### Typical ~mods locations

**Steam**
```
C:\Program Files (x86)\Steam\steamapps\common\MarvelRivals\MarvelGame\Marvel\Content\Paks\~mods
```

**Epic Games**
```
C:\Program Files\Epic Games\MarvelRivals\MarvelGame\Marvel\Content\Paks\~mods
```

(or wherever you installed the game)

## What it does

Same as the web version:

1. Opens every `.utoc` + matching `.ucas` in the folder.
2. Finds `MaterialInstanceConstant` exports that still use the old property layout.
3. Inserts the two missing slots that the Oct 30 2026 update added.
4. Re-validates the patched materials so appearance stays identical.
5. Rewrites the container (keeps encryption, recompresses only changed chunks).

Mods that are already up to date, or that contain no materials, are left alone.

## Notes

- Always keep a backup of your ~mods folder before mass-replacing files.
- After a future game update the layout may change again; this tool targets the Oct 30 2026 change specifically.
- The original web tool never uploaded your mods either – this offline CLI just removes the browser requirement.
