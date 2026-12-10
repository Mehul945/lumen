# Windows repaint compatibility patch

`i-slint-backend-winit` is Slint 1.9.2 from crates.io, with its original licenses
under `i-slint-backend-winit/LICENSES`. Lumen selects this copy using Cargo's patch
mechanism. The rendering change is in `renderer/sw.rs`: on Windows, each requested paint renders
and presents a whole frame rather than relying on retained native surface damage.
Linux retains the upstream partial rendering path. No redraw timer is added. Two upstream compile warnings are also scoped away
(the unused OpenGL import in software-only builds and a legacy macro warning).

This addresses the class of discarded/partially repainted Windows surfaces shown
in the user's photos. Upstream investigation of that class of problem:
https://github.com/slint-ui/slint/issues/13537

Keep this patch until a toolkit upgrade with Windows restore/DPI/invalidation
fixes has passed actual Windows runtime tests. Full-frame repaint increases work
per visible Windows paint; idle behavior remains event driven. The user's exact
Windows configuration cannot be reproduced by Linux/X11 checks alone.
