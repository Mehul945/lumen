# Lumen 0.3 — Tahoe reference design

Reference supplied by the user:
https://9to5mac.com/2025/06/10/macos-26-spotlight-gets-actions-clipboard-manager-custom-shortcuts/

- Match the pill-and-four-circles launcher proportions from the article's images.
- Replace blue selection and dense section headings with soft rounded list rows.
- Use cached glass-style SVG surfaces, larger text, category chips and local key badges.
- Keep one primary results list; Tab opens a detail preview when needed.
- Add working local Actions and on-demand current-text Clipboard modes.
- Keep clipboard text out of the usage index; no clipboard history is collected.
- Drop the pending-query mutex before search/clipboard work and prevent activation
  of stale results while a newer query is pending.
- Retain indexed files/apps, calculator, conversions, previews, live updates and
  native launch/reveal/copy operations.

The material is a static glass-style treatment, not Apple's Liquid Glass engine or
continuous backdrop blur. The article's Mail/Calendar/Contacts integrations and
clipboard history are not implemented. Windows and native Wayland appearance and
integration still need runtime acceptance testing.
