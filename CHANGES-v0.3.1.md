# Lumen 0.3.1 — native application icons

- Show the installed application's own icon in results and the detail preview.
- Resolve Linux desktop-entry icons using the desktop theme, inherited themes,
  hicolor and pixmap fallbacks; render vector icons and common raster formats.
- Extract Windows shortcut/executable icons through SHGetFileInfoW; release the
  returned icon and all temporary GDI objects after rendering.
- Load icons on a separate worker, cancel obsolete batches, and check both search
  generation and app path before updating a row.
- Bound the cache to 128 positive/negative entries, with 64×64 decoded images;
  repeated searches reuse cached pixels. Reindex clears the cache.
- Replace the Apple-style Applications symbol with a neutral grid and use a
  neutral app-window fallback when an icon is unavailable.

Indexing behavior is unchanged: automatic initial indexing and live file updates
within the selected root. This change adds no OS recent-files integration.

Linux runtime checks and a fresh native screen recording accompany the release.
Windows is cross-built and checked, but Windows runtime appearance and shell
integration still require testing on a Windows desktop.
