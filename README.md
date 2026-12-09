# Lumen

A native, local-first file and application search palette for Windows and Linux.
Rust + Slint, with a SQLite trigram index. No browser runtime or background network
service. This is a first working release, not complete macOS Spotlight parity.

Version 0.2 adds a Spotlight-style floating interface: a compact search bar when
empty, grouped results, blue selection, a detail preview and a small settings
control. The panel is frameless, stays above normal windows and hides when an
item launches. Drag the magnifier area to reposition it. Settings opens with
Ctrl+, or the sliders icon. Rounded transparency depends on desktop compositing;
the material and shadow use static painting, with no continuous backdrop blur.
On Wayland, client window positioning is compositor-controlled; centering and
dragging may be constrained by that compositor.

## Build and run

Install stable Rust using https://rustup.rs.

On Debian/Ubuntu, install the desktop development dependencies:

```sh
sudo apt-get install build-essential pkg-config libx11-dev libxi-dev libxtst-dev libxkbcommon-dev libfontconfig1-dev
cargo build --locked --release
./target/release/lumen
```

On Windows, install Rust with the MSVC toolchain and the Visual Studio C++ build tools:

```powershell
cargo build --locked --release
.\target\release\lumen.exe
```

Choose a specific folder on first launch:

```sh
lumen --root /absolute/path/to/documents
```

The default root is your home folder. Settings lets you change it. One root is
supported in this release; applications are also discovered from the OS's normal
application locations. First indexing can take time on a large home directory.

## Use

| Action | Control |
| --- | --- |
| Show or hide | Alt+Space, when available |
| Desktop shortcut fallback | Bind `lumen --toggle` in OS keyboard settings |
| Select a result | Up / Down, or click |
| Open app, file, folder or web result | Enter, double-click, or Open |
| Copy calculation result | Enter or Copy |
| Reveal a file | Ctrl+O or Reveal |
| Copy path / URL / answer | Ctrl+Shift+C or Copy |
| All / apps / files / folders | Ctrl+1 / Ctrl+2 / Ctrl+3 / Ctrl+4, or filter buttons |
| Hide without stopping live updates | Esc, Hide, or close the window |
| Stop the process | Sliders icon → Quit |
| Choose search folder or rebuild index | Ctrl+, or sliders icon |

Examples: `budget`, `bgt` (subsequence matching), `(24 + 6) * 7`, `10 km to mi`,
`32 f to c`, `? rust documentation`. A web-search result accompanies nonempty
queries in All. It opens only when explicitly activated.

Conversions support mm/cm/m/km/in/ft/mi; g/kg/lb/oz; c/f/k; s/min/h/day.
Use four tokens such as `10 km to mi` or `2 h in min`. Currency rates are not included.

Text/code previews read at most 4 KiB on the worker thread. Folder previews show up
to 16 names. Other formats show file information and open in their associated app.
The search matches names, not document contents or full paths.

## Resource design

- Index on disk; SQLite page cache configured to 2 MiB.
- At most 512 candidates transferred per search pass, 40 displayed search matches.
- Trigram lookup for literal queries of three or more characters. Short queries and
  subsequence fallback may scan the index; performance depends on the dataset.
- Ranking: exact name, prefix, substring, subsequence, with a bounded local usage bonus.
  Candidate limits mean fuzzy search does not guarantee every possible match.
- Latest query replaces stale pending input; outdated responses are discarded.
- Bounded event queue, coalesced updates and reconciliation after overflow.
- Watch only visible directories; no continuous disk polling or UI animation.
- Startup reconciliation plus manual reindex recovers changes missed while stopped.
- Hidden entries, symlinks, node_modules, target, build, dist, vendor, __pycache__,
  AppData, Windows and ProgramData are excluded. There is no exclusion editor yet.

Initial goals: near-zero settled idle CPU, background RAM below 50 MB, warm opening
below 100 ms and typical indexed search below 50 ms. See VALIDATION.md for actual
measurements and limitations; these goals are not universal guarantees.

## Platform notes

Linux app discovery reads visible `.desktop` entries from XDG application directories.
Launching uses `gio launch`; files/folders/URLs use `xdg-open`. Install GLib's `gio`
and `xdg-utils`, and configure your desktop's default applications. Terminal-only
desktop entries may depend on desktop-specific launcher support.

Windows discovers Start Menu `.lnk`, `.exe` and `.url` entries. Explorer handles
opening and revealing. The CI workflow builds and tests both OS targets when run;
its presence does not mean that a remote CI run has occurred.

Wayland global hotkeys vary by compositor. This release uses the desktop-managed
`lumen --toggle` fallback there. Alt+Space may already be reserved on X11/Windows;
the settings panel reports whether registration succeeded.
Clipboard support in this build uses X11 on Linux and may require XWayland in a
Wayland session. Native Wayland clipboard and hotkey integration are not yet validated.

Single-instance show/hide uses loopback TCP port 38471. It accepts only a fixed
toggle message; it cannot execute commands or query files. A port conflict with
another service is a known limitation. There is no autostart installer yet: add
the executable to your OS's startup applications if desired.

Index, settings and local usage counts live under `$XDG_DATA_HOME/lumen` (default
`~/.local/share/lumen`) on Linux and `%LOCALAPPDATA%\lumen` on Windows. Override with
`LUMEN_DATA_DIR`. To remove all local data, quit and delete that directory. File names
and paths are stored locally; document contents and clipboard history are not indexed.

## Verify and measure

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo run --locked --release --example benchmark -- 10000
```

The benchmark creates temporary real files, builds a disk index, reports median and
p95 timings over 50 iterations per query, then removes its fixture. Change the final
argument to test larger datasets. UI timing measures backend retrieval/ranking,
not the complete keystroke-to-pixel latency.

## Scope still ahead

Full document/PDF search, OCR, image thumbnails, clipboard history, plugins, cloud
integrations, multiple configurable roots, custom hotkey selection, installers,
code signing and automatic updates are not implemented. Real Windows and Wayland
desktop validation remains necessary before calling this production-ready there.

The repository includes regular milestone commits and a Windows/Linux GitHub Actions
workflow. A source archive includes a Git bundle so those commits can be restored:

```sh
git clone lumen-history.bundle lumen
```

Original source is MIT licensed. Slint and other dependencies retain their own
licenses. The included binaries use Slint's Royalty-free license with the AboutSlint
widget accessible through About. Full dependency notices are included in
THIRD_PARTY_NOTICES.txt.
