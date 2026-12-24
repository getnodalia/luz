# Luz app icon

**Figure:** Louis Daguerre. A pioneer of photography, the craft a RAW developer serves.

**Style:** the tile is the figure's face, in flat geometric shapes, and one feature is a piece of what
the app does: one eye is a lens. Pure vector: no raster, no gradients. Nodalia icon family: one historical
figure per app, one treatment per suite. This is the official icon; Preferences offers two more
drawings of the same idea, which come from the `nodalia-app-icon` crate.

**Tile:** 512 × 512 viewBox, rounded square `rx=112`, clipped; no border or roundel.

**Provenance:** an original drawing by Nodalia, written in code in
[nodalia-design](https://github.com/getnodalia/nodalia-design)'s `packages/app-icon`. No portrait or
other picture is traced or copied.

**Linux:** the hicolor icons (`hicolor/scalable` and every PNG size) put the tile on the Nodalix
app grid, like the Colloid icons around it: a 224 px tile inside a 256 px canvas (16 px margin),
a 51.5 px corner radius and a soft shadow. Every file is made by
`tools/app-icon` in [nodalia-design](https://github.com/getnodalia/nodalia-design). macOS, the Windows `.ico` and the
1024 px render keep the full-bleed tile. The window and taskbar icon on Windows is the 256 px
hicolor PNG, so it has the Linux margin and shadow.

## Files

| File | What |
|---|---|
| `luz.svg` | master: the vector drawing on the full-bleed tile (canonical) |
| `luz-small.svg` | lighter 512 px version; also the web favicon where there is one |
| `luz-1024.png` | 1024 px render (store listings, docs) |
| `luz-macos-512.png` | runtime window/Dock icon on macOS (embedded by `apps/luz/src/main.rs`) |
| `luz.icns` | macOS bundle icon (`CFBundleIconFile`) |
| `luz.ico` | Windows icon, 16-256 px, embedded in `luz.exe` by `apps/luz/build.rs` |
| `hicolor/<n>x<n>/apps/dev.danielmiguelt.Luz.png` | Linux icon theme, 16-512 px; the 256 px one is also the runtime window icon on Windows and Linux |
| `hicolor/scalable/apps/dev.danielmiguelt.Luz.svg` | Linux scalable icon (Nodalix app grid) |

The app id is `dev.danielmiguelt.Luz`: the Wayland app id and the `.desktop` file
(`packaging/linux/dev.danielmiguelt.Luz.desktop`). Its `Icon=` is the Nodalia name, `dev.danielmiguelt.Luz`,
so an icon theme can tell Luz from the Nodalia app that shares the id; `packaging/linux/package.sh` installs the
hicolor icons under both names. To install by hand, copy the contents of `hicolor/` into `/usr/share/icons/hicolor/`
(`cp -R hicolor/. /usr/share/icons/hicolor/`, or `~/.local/share/icons/hicolor/`), copy each `dev.danielmiguelt.Luz.*` there to `dev.danielmiguelt.Luz.*`, and put
the `.desktop` file into `applications/`.

## Regenerate

From a checkout of [nodalia-design](https://github.com/getnodalia/nodalia-design):

```bash
python3 tools/app-icon/apply.py luz PATH/TO/luz --old PATH/TO/luz/assets/app-icon/luz-1024.png
```

It writes every file here again, each in its own format, size and grid.
