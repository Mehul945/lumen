# Spotlight interface revision — v0.2.0

Match the familiar macOS Spotlight search panel, keeping the native Rust backend.
Reference: Apple's Spotlight documentation and the classic macOS search layout.

## Design

- Material #f1f1f4, preview #f8f8fa, ink #252529, muted #77777f,
  divider #d5d5db and selection #2766db.
- System sans-serif, 26 px search text, 13 px results, 11 px section labels.
- A frameless 680 px panel with rounded corners and a quiet shadow.
- Empty state is a single search bar. Typing reveals grouped results on the left
  and a preview on the right. Settings and About stay behind a small control.
- Strong blue selected row with white text, small file-type icons, restrained
  separators and a small keyboard hint/footer. Hide operational timings in the
  settings view so the main surface stays focused on finding things.
- Keep keyboard filters, app/file/folder launch, reveal, copy, live updates and
  local quick answers. Escape first closes secondary panels, then hides Lumen.
- Custom material painting is event-driven. No continuous animation or live blur
  pass. Rounded transparency/shadow depend on desktop compositing support.

## Review

The old design's app header, broad toolbar, large input border and always-visible
management controls are replaced by the layout requested by the user. The result
is deliberately familiar rather than a new branding direction. Original vector
icons and system fonts avoid bundling Apple-specific assets.

## Verification

Compile native and Windows targets, run existing core checks, inspect collapsed,
result, calculator and settings screenshots, and update the real UI recording.
Remeasure idle resource usage; preserve the prior release and its evidence.
