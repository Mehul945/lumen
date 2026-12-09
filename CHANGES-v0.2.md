# Lumen 0.2 — Spotlight-style interface

- A frameless 680 px search surface with rounded corners and a static soft shadow.
- A single search bar when empty; results and a preview expand as you type.
- Borderless 26 px input, original vector icons, Top Hit/category headings and
  blue keyboard selection. DejaVu Sans on Linux; Segoe UI on Windows.
- Compact filter controls, smaller preview actions and feedback in the footer.
- Search settings behind the sliders control or Ctrl+comma; timing/index details
  stay in that view. About and Quit remain accessible from settings.
- Launching or revealing an item hides the palette. Copying answers keeps it open.
- Monitor centering, focus restoration and drag-to-reposition from the search icon.
- Existing indexing, app discovery, calculator, conversions and shortcuts retained.

The material is painted once per relevant update. It does not run an animated blur
effect. Transparent corners and shadow appearance depend on desktop composition;
the Windows executable still needs runtime validation on a Windows desktop.

The original v0.1 release, tag and measurements remain in the repository. The
updated recording exercises the real v0.2 application, including the compact state.
