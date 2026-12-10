# Lumen delivery plan

Build a small, local-first Spotlight-style launcher for Windows and Linux.
Performance is a design constraint; numeric budgets remain targets until measured.

## Milestones and commits

1. Establish architecture, visual design, scope and acceptance checks.
2. Implement Rust search, persistent indexing, application discovery, calculator,
   conversions, previews and safe launch actions with meaningful tests.
3. Build the native keyboard-first interface, background updates, shortcut support,
   settings and release workflow.
4. Run checks, measure performance, record the actual running application and
   package source, available binaries, documentation and recording.

## Architecture

- Rust core with a Slint native UI; no browser runtime, network service or AI model.
- SQLite disk index; bounded query results and a small in-process cache.
- Filesystem notifications, coalesced updates, explicit reindex and startup reconciliation.
- Index user-selected roots, skip hidden/build directories and symbolic links.
- Background worker owns the database. UI requests replace stale pending searches.
- Platform adapters discover Linux desktop entries and Windows Start Menu shortcuts.
- Global shortcut where supported; compositor-managed shortcut fallback on Wayland.
- File and folder launching uses OS argument APIs, never an interpolated shell command.

## First release scope

Apps, files and folders; fuzzy ranking; keyboard navigation; open/reveal/copy path;
bounded text preview; arithmetic; unit conversion; browser search; configurable root;
local usage ranking; live updates; index status and reindex. This is an initial release,
not a claim of complete parity with every macOS Spotlight integration. OCR, PDF content
indexing, clipboard history, plugins and cloud integrations are future work.

## Visual direction

A compact cool-white palette over a slate desktop: ink #17283a, muted #68798a,
surface #f8fafc, border #dce4ed, selection #e7efff, accent #3868c8. System sans-serif,
large search input, left-aligned result names, quiet metadata, a useful preview pane,
visible keyboard hints. Avoid continuous animation and redraw while hidden.

## Acceptance

- Unit/integration tests cover ranking, SQL escaping, calculator limits, conversions,
  indexing, deletion, exclusions and persistence.
- Format, lint and native release build where toolchains are available.
- Exercise actual UI with real fixture files; record implemented interactions.
- Report measured dataset/hardware context, build targets and unverified integrations.
- Targets: near-zero settled idle CPU, background RSS <50 MB, warm open <100 ms,
  typical search <50 ms. Never present these as achieved without measurement.

## Delivery status

- Completed milestones 1–4 with separate commits.
- Linux and Windows x86_64 release executables built. Windows is cross-compiled;
  runtime acceptance on a Windows desktop remains open.
- Eight tests, formatting and Linux/Windows-target Clippy checks pass.
- Captioned recording demonstrates the implemented Linux UI and actions.
- 100,000-file search benchmark: p95 1.2–19.7 ms across six queries.
- Small-index hidden RSS 54.2 MiB: the <50 MiB target remains unmet. Idle CPU
  0.20% in a 5-second sample; IPC show-to-visible check 23.7 ms.
- Full measurement context and remaining feature/platform scope: VALIDATION.md.

## v0.2 Spotlight styling revision

The requested follow-up replaces the broad launcher window with a compact floating
Spotlight-style bar. STYLE.md records the design choices; CHANGES-v0.2.md lists the
resulting behavior. The new release retains the existing native search engine and
adds collapsed/expanded search states, grouped results, static material/shadow,
monitor centering and focus restoration. Updated builds and a real UI recording
are included with the v0.2 release.

## v0.3 supplied Tahoe reference

Inspected the images in the user's 9to5Mac article and followed DESIGN-TAHOE.md.
Added the detached circular modes, glass-style material, soft single-list layout,
category chips and optional detail preview. Local Actions and current-text
Clipboard controls are functional; no clipboard history monitoring was introduced.
Both release targets build, ten tests and lint checks pass, and a refreshed real
recording includes mode controls and clipboard non-persistence checks. Updated
measurement details are in VALIDATION.md and measurements/v0.3/.

## v0.3.1 native application icons

Replace the generic Apple-style symbol with each application's installed icon in
the result list and detail panel. Use a neutral grid for Applications mode and a
neutral fallback when icon resolution fails. Keep decoding off the search/UI
threads, bound the cache, reject obsolete result updates, and release OS handles.
Ship refreshed Linux/Windows builds, a native recording and measurements. Native
Linux checks, 13 tests and Linux/Windows-target lint checks pass; Windows runtime
acceptance remains open. See CHANGES-v0.3.1.md and measurements/v0.3.1/.

## v0.3.2 Windows repair and installers

Treat the user's two photos as evidence of partial/stale Windows presentation,
with separate dismissal problems. Add event-driven full Windows repaint/present,
native Escape and focus-loss dismissal, compact reopen state, and automated
MSIX/.deb packaging. Preserve the software renderer and bounded icon cache.
Check initial geometry, repeated expand/collapse, child-focus Escape and actual
outside clicks under a window manager. Keep Windows runtime verification and
GitHub-hosted packaging runs explicitly separate from local Linux checks.


## v0.3.3 app coverage and activation repair

Use Windows' registered app catalog and Shell image/activation interfaces; keep
Start Menu fallback and the bounded icon cache. Add app aliases and an apps-only
matching pass, rank apps before files, and replace double-click activation with
single click. Dispatch OS launch work away from the UI, report failures, and
verify both input paths and default-browser URL handoff. Preserve the prior native
Escape/outside dismissal, packages and automatic initial indexing. Include real
Windows catalog/icon coverage in the existing CI tests; keep runtime evidence
separate from Linux cross-builds and controlled URL receivers.
