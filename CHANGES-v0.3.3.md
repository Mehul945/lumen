# Lumen 0.3.3 — Windows apps, web handoff and single-click launch

- Resolve bare packaged AppUserModelIDs within `shell:AppsFolder` before native
  launch and icon extraction. Windows can return these IDs even when an absolute
  parsing name is requested; interpreting them as paths prevented apps such as
  Calculator, Notepad and Teams from opening or showing their icons.
- Enumerate Windows' registered AppsFolder catalog so packaged apps such as modern
  Microsoft Teams can appear without a physical Start Menu shortcut. Retain a
  case-insensitive Start Menu shortcut scan as a fallback.
- Keep canonical Shell identities for packaged apps; use those identities for
  launching and IShellItemImageFactory icon extraction. Retain HICON fallback for
  classic shortcuts/executables. Decode/caching remains on the bounded icon worker.
- Match app brand aliases and separate words, including ms teams, Microsoft Teams
  and msteams. Matching apps precede file results and usage history in All.
  A separate apps-only candidate pass prevents large file result sets hiding apps.
- A single result click activates the same callback as Enter. It no longer waits
  for a second click. Launch handoff runs on a sleeping worker with one pending
  request, leaving the UI thread responsive.
- Open Windows URLs through ShellExecuteEx and the registered default browser,
  rather than treating URLs as Explorer file arguments. Use PIDLs for registered
  app activation. Do not invoke cmd or PowerShell for user search text.
- Surface native launch/association errors. Linux also monitors nonzero desktop
  launcher exits. Reject obsolete errors after another query, and guard native
  focus events so an old blur cannot immediately hide the error feedback.
- Add a Windows-native catalog/icon test for CI, alias/ranking/web-encoding tests,
  native single-click/Enter and URL-handoff checks, and an app diagnostic command.

The visible result list remains bounded at 40. Windows catalog enumeration and
the apps-only matching pass are capped at 4096; unregistered portable executables
with no shortcut are not discovered by recursively scanning all disks. Restart or
Reindex refreshes installed apps; the application does not poll the catalog.

Linux runtime checks and Windows cross-build checks are included. Native Windows
Teams/icon/browser behavior still requires Windows runtime confirmation. The
Windows CI test exercises registered app enumeration and actual icon extraction
when the workflow runs; no GitHub-hosted run is claimed here.
