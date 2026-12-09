# Release validation — 2026-12-09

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
