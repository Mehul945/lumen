# Lumen 0.3.2 — dismissal, Windows repaint and packages

- Handle Escape at the native window level so one press hides the whole launcher,
  including when a settings field or other child control owns keyboard focus.
- Hide on window focus loss, including a click into another application. Ignore a
  deferred blur if the window has already regained focus.
- Reopen with an empty compact launcher and search focus.
- Render and present complete Windows software frames on requested paints, avoiding
  reliance on native surface contents surviving hide/show, restore or invalidation.
  This is a conservative compatibility patch for the partial/stale surfaces in
  the user's photos. It adds no timer or idle repaint loop. Linux keeps upstream
  partial rendering. Windows runtime confirmation on the affected PC remains open.
- Add GitHub Actions for Ubuntu 24.04 amd64 .deb and Windows x64 MSIX packages.
  MSIX uses Windows SDK MakeAppx validation and optional certificate signing.
- Add package staging tests, desktop integration assets, native dismissal/resize
  smoke checks and package installation checks in the Ubuntu workflow.

The Windows backend copy and patch rationale are in vendor/README.md, with the
original Slint licenses preserved. Full-frame paints do more work per visible
Windows frame; they remain event driven. The exact Windows resource cost has not
been measured in this Linux environment. Packaging and signing instructions are
in PACKAGING.md. No GitHub-hosted run or MSIX install has occurred here.
