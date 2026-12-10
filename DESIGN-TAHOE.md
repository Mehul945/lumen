# Tahoe reference revision — v0.3

Reference supplied by the user:
https://9to5mac.com/2025/06/10/macos-26-spotlight-gets-actions-clipboard-manager-custom-shortcuts/

Reviewed the article's launcher-buttons, quick-key/action, inline form and clipboard
screenshots. The intended design is macOS 26 Tahoe's rounded glass launcher.

## Visual plan

- Collapsed: a 512 × 76 px search pill plus four detached 76 px circular mode
  controls for Applications, Files, Actions and Clipboard, spaced 12 px apart.
- Expanded: one 864 px rounded material panel, a large borderless search field,
  soft category chips, roomy result rows and translucent gray/teal selection.
- Preview is an explicit detail view opened with Tab or the preview control.
- Glass palette: ivory #f8f8f1, fog #e8f1f3, cyan #c7edf5, ink #253035,
  muted #819298, white edge highlights. System sans-serif with 28 px search
  text, 17 px result titles and 13 px secondary text.
- Original outline icons and a static painted material/shadow. No perpetual blur,
  animation loop, external service or added background polling.

## Functional scope

Keep indexed search, app/file launch, calculator/conversions, previews, settings,
live updates and keyboard navigation. Make the four mode controls useful:

- Applications and Files browse the existing local index.
- Actions expose existing local operations (settings, reindex, open search folder,
  About, hide and quit), with short keys displayed beside matching actions.
- Clipboard reads the current text clipboard on demand and allows preview/copy.
  No clipboard history collection, image clipboard support or background monitoring
  is introduced in this design revision. Refresh is explicit.

Do not add inert Mail/Calendar/Contacts categories or fake message actions to copy
the screenshots. This revision follows their layout using Lumen's working features.

## Review and verification

The preceding blue selection, dense section headings and always-present split
preview are replaced by the supplied reference's softer single-list layout. Test
the native UI in debug first, inspect screenshots, then freeze the design before
building both release targets. Verify actions, on-demand clipboard, mode buttons,
Tab preview, existing operations and idle resource usage in a real recording.
