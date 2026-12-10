# Lumen

A native, local-first file and application search palette for Windows and Linux.
Rust + Slint, with a SQLite trigram index. No browser runtime or background network
service. This is a first working release, not complete macOS Spotlight parity.

Version 0.3.3 follows the macOS 26 Tahoe design supplied in the reference article:
a large search pill, four detached circular mode controls, translucent glass-style
surfaces, soft selected rows, category chips and a single results list. Tab opens
the optional detail preview. The panel is frameless, stays above normal windows
and hides when an item launches. Drag the magnifier to reposition it. Settings
opens with Ctrl+, or the sliders icon. Rounded transparency depends on desktop
compositing; cached SVG surfaces and static shadows add no continuous blur pass.
On Wayland, client window positioning is compositor-controlled; centering and
dragging may be constrained by that compositor.

A single Escape dismisses the whole launcher, including settings, About and the
preview. Clicking another application (losing window focus) also dismisses it.
Reopening starts with an empty compact search bar. Windows uses complete
event-driven software paints to avoid stale transparent fragments after native
window invalidation; Linux keeps partial rendering. No idle redraw timer is used.

For GitHub Actions builds of Windows MSIX and Ubuntu .deb packages, see
[PACKAGING.md](PACKAGING.md). MSIX signing is optional in CI; unsigned MSIX output
must be signed before normal Windows installation.

Application results and their detail previews use native application icons.
Linux reads each desktop entry's Icon field and resolves it through the selected
icon theme (PNG/SVG/ICO/JPEG). Windows enumerates the registered AppsFolder catalog and uses the Shell image
factory for packaged and desktop apps, with classic shortcut/executable fallback. A neutral application-window icon is used when an icon cannot be loaded;
the Applications mode control uses a neutral grid.

Matching apps appear before file results in All. App aliases such as `ms teams`,
`Microsoft Teams` and `msteams` match the installed Teams entry. Windows also scans
Start Menu shortcuts as a fallback, including uppercase .LNK extensions. The list
shows up to 40 results; refine the query to find another app. The Windows catalog
and apps-only matching pass are bounded at 4096. Portable apps without a Windows
registration or shortcut are outside that discovery scope.

A single click and Enter use the same activation callback. OS launch handoff runs
on a separate worker with one pending request; it does not wait for the launched
app to finish starting. Web results open in the OS default browser. Native errors
and failing desktop launcher exits are shown in the launcher. Website/network
availability and the browser's own startup time remain outside Lumen's control.

Icons load on a separate sleeping worker so decoding does not hold up search.
The cache is limited to 128 entries at 64×64 pixels (at most 2 MiB of cached pixel
data, excluding toolkit copies and decoding overhead). Old search generations
cannot update new result rows. Reindex or restart refreshes the icon cache after
an icon/theme change. Linux can explicitly select a theme with LUMEN_ICON_THEME.

## Build and run

Quit the previous Lumen instance before trying a new build. Starting a second
binary toggles the already running background instance; it does not replace it.
You can verify the running version in About.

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
| Select a result for preview | Up / Down |
| Open app, file, folder or web result | Enter, single click, or Open |
| Copy calculation result | Enter or Copy |
| Reveal a file | Ctrl+O or Reveal |
| Copy path / URL / answer | Ctrl+Shift+C or Copy |
| All / apps / files / folders / actions / clipboard | Ctrl+1 through Ctrl+6, or category chips |
| Toggle detail preview | Tab or Preview |
| Hide without stopping live updates | Esc, Hide, or close the window |
| Stop the process | Sliders icon → Quit |
| Choose search folder or rebuild index | Ctrl+, or sliders icon |

Examples: `budget`, `bgt` (subsequence matching), `(24 + 6) * 7`, `10 km to mi`,
`32 f to c`, `? rust documentation`. A web-search result accompanies nonempty
queries in All. It opens only when explicitly activated.

The circular controls browse Applications, Files, Actions and Clipboard. Local
actions have predefined short keys: `st` settings, `re` reindex, `sf` open the search
folder, `ab` About, `hi` hide and `qt` quit. Exact keys also appear in All search.
They are fixed local commands; custom key assignment and Apple App Intents are not
implemented.

Clipboard reads the current **text** clipboard only when selected or refreshed.
The view caches at most 16,384 characters in memory and can preview/copy that text.
There is no background clipboard polling, clipboard-history collection, image
clipboard support or clipboard-content persistence in the search/usage database.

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
- Results cannot be activated while a newer query is still pending.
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


## App diagnostics

`lumen --diagnose-apps /path/to/report.json` writes discovery and icon-test counts,
plus any Teams display names and their icon status. It launches no app and works
without opening or toggling the existing Lumen window. On Windows, supply a full
report filename, for example:

```powershell
Start-Process -FilePath .\lumen.exe -Wait -ArgumentList "--diagnose-apps `"$PWD\lumen-app-report.json`""
```

The report contains application names, but no complete installed-app inventory or
file contents. It can help investigate differences on an actual Windows machine.
