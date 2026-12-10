# Release validation — 2026-12-10

## v0.3 Tahoe reference revision

The supplied article's four images were inspected directly. The native interface
now follows its pill-and-detached-circles launcher and soft glass-style results
list. The material is a cached SVG surface with a static shadow, with no live blur
pass or animation loop. The recording uses an original static gradient as the
isolated desktop background; no Apple wallpaper or article image is bundled.

Linux and Windows x86_64 release builds completed. Ten core tests, formatting and
Clippy with warnings denied passed on Linux; Windows-target Clippy also passed.
Windows and native Wayland appearance/integration remain runtime-unverified.

The real Linux recording verified Applications/Files mode controls, app and file
launch, selection, Tab preview, reveal, calculator copying through an independent
clipboard reader, local actions, reindex/settings, explicit clipboard refresh/copy,
live file updates, global hide/show, instance toggle and Quit. A read-only SQLite
check confirmed the two clipboard test strings were absent from usage history.
Only current text is read on demand; clipboard history and image clipboard support
are not implemented. Browser navigation/network completion remains unexercised.

Small-index demo measurements: **56.3 MiB hidden RSS**, **0 CPU ticks observed over
5.004 seconds**, and **9.8 ms IPC show-to-visible**. This is about 2.6 MiB more RSS
than the v0.2 sample. The original <50 MiB target remains unmet. The short idle
sample is not a guarantee of zero CPU or battery use, and mapped-window visibility
is not first-pixel latency. Raw checks, measurements and recording chapters are
in measurements/v0.3/. The unchanged index-engine benchmark remains the v0.1
baseline below; it was not rerun for this visual revision.

The pending-query mutex is released before executing search/clipboard work, and
activation is disabled while a newer query is pending. Native focus requests still
depend on a functioning desktop window manager as described in the v0.2 notes.

## v0.2 Spotlight interface revision

The v0.2 release adds the compact Spotlight-style native interface described in
STYLE.md and CHANGES-v0.2.md. The original search engine is unchanged; the search
benchmark below remains the v0.1 engine baseline.

The refreshed real Linux recording covers the collapsed bar, grouped results,
selection, calculator/conversions, launch-and-hide, file/folder actions, live
updates, preferences, About, Quit and show/hide. It was recorded with a
lightweight X11 compositor so transparent corners and the static shadow are visible.
No continuous backdrop blur or animation is added to the app.

In the new small-index demo: hidden RSS 53.7 MiB; idle CPU 0.20% over 5 seconds;
IPC show-to-visible 12.6 ms. The <50 MiB goal remains unmet. These short samples
have the same measurement limitations described below. Windows remains cross-built
and runtime-unverified. Updated raw evidence is in measurements/v0.2/.

Additional UI checks passed for the 104 px collapsed window, empty Return not
launching an invisible result, native drag movement, settings expansion and
Escape ordering, and toggle visibility. Native focus activation is requested
through Winit/the desktop manager. That activation could not be independently
verified here: the sandbox's headless X server has no running window manager,
and Xfwm's Xfconf service could not initialize. The UI driver explicitly focuses
the window during its keyboard exercises.

The following sections retain the original release measurements for comparison.

## Builds and checks

- Native Linux x86_64 optimized release build: passed.
- Windows x86_64 GNU cross-build: passed; PE imports contain system DLLs only.
- Eight core integration tests: passed on Linux.
- Rust formatting: passed.
- Clippy with warnings denied, all targets: passed on Linux and for the Windows target.
- Dependency note: meval's transitive nom 1.2.4 emits a future Rust compatibility
  notice. Current compilation and checks pass; Cargo.lock is included.
- GitHub Actions workflow supplied for native Linux and Windows builds/tests.
  No remote workflow run or Windows desktop runtime session was available here.

## Search benchmark

Environment: Debian 13 sandbox, x86_64, glibc 2.41, Intel Xeon Platinum 8573C
(9 logical CPUs reported); Rust 1.100.1, optimized release profile, SQLite bundled.
These are measurements on this environment, not promises for other hardware.

Fixture: 100,000 real files in 100 folders, plus discovered applications: 100,153
indexed entries. Initial indexing: 5,490 ms. Steady index size after checkpoint:
52,273,152 bytes (about 49.9 MiB). Each timing uses 50 warm iterations, bounded
candidate retrieval and ranking. UI rendering is not part of these timings.

| Query | Median | p95 | Returned matches |
| --- | ---: | ---: | ---: |
| budget | 2.154 ms | 3.155 ms | 40 |
| report 000042 | 1.267 ms | 2.074 ms | 1 |
| qbr (subsequence fallback) | 1.371 ms | 2.129 ms | 40 |
| x (one character) | 1.568 ms | 2.450 ms | 40 |
| Project | 0.566 ms | 1.213 ms | 40 |
| no-such-document | 13.678 ms | 19.692 ms | 0 |

The first profile exposed a 75 ms median for a common term. Removing unbounded
candidate sorting, adding indexed prefixes and limiting fuzzy fallback to queries
without literal matches resolved that bottleneck. Cold-cache disk performance,
million-file datasets and sustained heavy filesystem churn remain unmeasured.

## Desktop exercise

The recording uses the real optimized Linux application under X11/Xvfb with a
software renderer. Demo documents are actual files; app launch opens the installed
Mousepad editor; reveal opens Thunar. Calculator and path copying are checked with
an independent X11 clipboard reader. No simulated UI is used.

Covered interactions: filename search, subsequence matching, keyboard selection,
text and folder previews, apps/files/folders filters, calculator, unit conversion,
app launch, file opening, reveal, path copying, live creation/rename/deletion,
explicit web-search result, settings/reindex/root changes, hide/show, global hotkey,
single-instance toggle, About and Quit.

The recording shows the browser handoff result; external browser navigation and
web search network completion are not exercised. Windows and native Wayland
hotkeys/clipboard/window focus remain runtime-unverified. Windows and Wayland
should receive manual acceptance testing before production deployment.

Resource measurements use the small demo index (about 60 entries), not the
100,000-file benchmark index:

| Metric | Observed | Initial goal |
| --- | ---: | ---: |
| Hidden process RSS | 54.2 MiB | Below 50 MiB — not met |
| Settled hidden CPU, 5-second sample | 0.20% | Near zero |
| Toggle command through mapped-window visibility | 23.7 ms | Below 100 ms |

The show measurement includes launching the toggle command and checking X11
visibility; it is not an instrumented first-pixel measurement. RSS includes mapped
code/shared pages and font/rendering state. A DejaVu Fontconfig configuration was
used for the headless display because its default sans-serif selection was a WOFF2
font unsupported by this toolkit version. Font collections and desktop backends
can change memory use. No battery-life or prolonged idle claim is made from a
five-second sample. Raw metrics and recording chapters are included with the release.

## Known scope limits

This release searches names, not document contents. OCR, PDF extraction, clipboard
history, plugins, multiple roots, thumbnails, installer/autostart management, code
signing and update delivery are not implemented. It does not claim complete macOS
Spotlight feature parity. Subsequence matching is bounded and does not implement
arbitrary edit-distance typo correction.

The supplied Linux binary requires x86_64 and glibc 2.39 or later, plus desktop
runtime libraries and fonts. Build from source on older distributions. The Windows
binary targets x86_64 and is unsigned. Source and a full Git history bundle are
included so the release can be reviewed and rebuilt.


## Version 0.3.1 native application icons

- `cargo test`: 13 tests passed (10 search/behavior tests and 3 icon tests).
- Native and Windows-target Clippy with all targets and warnings denied passed.
- Optimized Linux and Windows GNU x86_64 builds passed.
- Icon tests cover desktop-entry section selection and escaping, PNG premultiplied
  alpha, SVG aspect ratio/transparency, repeated-cache reuse, refresh after file
  changes, invalid-image fallback, bounded negative caching and Windows black/white
  icon composition/channel ordering.
- The native Linux UI shows the installed Mousepad icon in both list and preview;
  Thunar results have their own icons. The Applications control uses a neutral grid.
- Search-generation and result-path guards prevent obsolete asynchronous icon
  callbacks from changing newer results. This guard was reviewed in code; Windows
  runtime behavior remains unverified.

The worker sleeps on a channel when idle. Its cache holds at most 128 entries and
2 MiB of decoded pixel data. That bound excludes temporary decoder allocations,
icon-theme lookup metadata and toolkit image copies. Icons are not stored in the
SQLite index. The prior automatic indexing behavior is unchanged.


The refreshed optimized Linux recording passed all nine interaction checks in
`measurements/v0.3.1/ui-checks.json`. Its small demo index measured 58.34 MiB hidden
RSS, 0.20% process CPU across a 5.00-second settled hidden sample, and 16.31 ms
between launching the IPC toggle and observing a visible window. These are short
headless X11 samples, not battery-life or production Windows measurements. The
initial below-50-MiB RSS target remains unmet. Earlier 100k-file search benchmarks
are historical; they were not rerun for this icon-only change. The separate icon
worker does not change the SQLite search query path.


## Version 0.3.2 dismissal, repaint and packaging

- Rust: 13 tests passed, formatting passed, native and Windows-target Clippy with
  warnings denied passed; both optimized Linux/Windows GNU x86_64 builds passed.
- Python: 3 package staging tests passed, checking manifest identity/version,
  XML escaping, executable/assets/license inclusion, PNG dimensions, rejection of
  invalid inputs and preservation of an existing staging directory.
- Actionlint 1.7.12 accepted `.github/workflows/packages.yml` without findings.
- Real optimized Linux UI under X11/Xvfb, Openbox and xcompmgr passed 8 desktop
  checks: initial geometry, 8 expand/collapse cycles, internal clicks, Escape from
  preview/settings input/About, outside clicks in compact and expanded states,
  and working search/icons after reopening. An isolated WM configuration leaves
  Alt+Space available to Lumen. The test waits for asynchronous window transitions
  instead of assuming debug rendering completes within 100–200 ms.
- The full optimized desktop exercise passed its 9 existing checks and was
  refreshed for the new Escape/reopen semantics. The recording appends the native
  dismissal checks. No simulated UI or generated screenshots are used.
- The new Windows path renders and presents complete requested software frames;
  the code compiles for Windows, but the visual repair in the user's photographs
  remains unverified on their Windows desktop. Linux tests cannot prove that fix.
- MSIX staging is tested here. Windows SDK MakeAppx validation, signing and actual
  installation must run on Windows. No GitHub-hosted workflow run has been claimed;
  this project has no configured Git remote in this environment.

The refreshed small-index Linux exercise measured 57.96 MiB hidden RSS, zero CPU
clock ticks during a 5.00-second hidden sample, and 19.75 ms IPC show-to-visible.
These short measurements do not establish battery life or Windows resource use.
The original below-50-MiB RSS target remains unmet. Full Windows paints increase
visible per-frame work and add no idle repaint timer; Linux retains partial paints.

The local .deb is built with explicit conservative shlibs overrides because this
minimal development image lacks dpkg ownership/symbol metadata for its system
libc/libgcc files. ELF inspection verifies a maximum GLIBC requirement of 2.39;
libc6 >= 2.39 and libgcc-s1 >= 4.2 are declared along with dynamically loaded
X11/Wayland/font dependencies, fonts, theme and xdg-utils. The GitHub Ubuntu job
uses its normal dpkg database instead, builds on Ubuntu 24.04, then installs and
checks the package. Local package content/extraction tests are separate from an
actual Ubuntu installation, which has not run in this environment.
