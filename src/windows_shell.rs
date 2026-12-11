//! The Windows app catalog, icons and launch targets share one Shell identity.
//! COM interfaces and allocations never leave their owning worker thread.
use std::{mem::size_of, path::PathBuf};
use windows::{
    core::{Interface, HSTRING},
    Win32::{
        Foundation::SIZE,
        System::Com::*,
        UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL},
    },
};

pub const ITEM_PREFIX: &str = "shellitem:";

struct Apartment(bool);
impl Apartment {
    fn enter() -> windows::core::Result<Self> {
        // SAFETY: Every successful initialization is balanced on this thread.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()?;
        }
        Ok(Self(true))
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

unsafe fn display_name(item: &IShellItem, kind: SIGDN) -> windows::core::Result<String> {
    let value = item.GetDisplayName(kind)?;
    let result = value.to_string();
    CoTaskMemFree(Some(value.0.cast()));
    Ok(result?)
}

pub fn applications() -> windows::core::Result<Vec<(String, PathBuf)>> {
    let _com = Apartment::enter()?;
    // SAFETY: Typed Shell interfaces release themselves before the COM guard.
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut apps = Vec::new();
        for _ in 0..4096 {
            let mut next = [None];
            let mut fetched = 0;
            items.Next(&mut next, Some(&mut fetched))?;
            if fetched == 0 {
                break;
            }
            if let Some(item) = next[0].take() {
                if let (Ok(name), Ok(id)) = (
                    display_name(&item, SIGDN_NORMALDISPLAY),
                    display_name(&item, SIGDN_DESKTOPABSOLUTEPARSING),
                ) {
                    if !name.trim().is_empty() && !id.is_empty() {
                        apps.push((name, PathBuf::from(format!("{ITEM_PREFIX}{id}"))));
                    }
                }
            }
        }
        Ok(apps)
    }
}

fn parsing_name(target: &str) -> String {
    let Some(id) = target.strip_prefix(ITEM_PREFIX) else {
        return target.to_owned();
    };
    // AppsFolder's SIGDN_DESKTOPABSOLUTEPARSING can return a bare AppUserModelID
    // for packaged apps. It is only meaningful inside AppsFolder, even though
    // desktop apps can return an absolute filesystem or Shell namespace path.
    if std::path::Path::new(id).is_absolute() || id.starts_with("::") || id.starts_with("shell:") {
        id.to_owned()
    } else {
        format!("shell:AppsFolder\\{id}")
    }
}

unsafe fn item(target: &str) -> windows::core::Result<IShellItem> {
    SHCreateItemFromParsingName(&HSTRING::from(parsing_name(target)), None)
}

pub fn open(target: &str) -> Result<(), String> {
    let _com = Apartment::enter().map_err(|e| format!("Windows Shell unavailable: {e}"))?;
    // SAFETY: Strings, optional PIDL and COM objects outlive the synchronous Shell
    // handoff. We do not wait for the launched application's startup or exit.
    unsafe {
        let file = HSTRING::from(target);
        let mut execute = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        let pidl = if target.starts_with(ITEM_PREFIX) {
            let shell_item =
                item(target).map_err(|e| format!("Application is no longer registered: {e}"))?;
            let pidl = SHGetIDListFromObject(&shell_item)
                .map_err(|e| format!("Cannot resolve application: {e}"))?;
            execute.fMask |= SEE_MASK_IDLIST;
            execute.lpIDList = pidl.cast();
            Some(pidl)
        } else {
            execute.lpFile = windows::core::PCWSTR(file.as_ptr());
            None
        };
        let result=ShellExecuteExW(&mut execute).map_err(|e|format!("Could not open with Windows Shell: {e}. Check the default browser or application association."));
        if let Some(pidl) = pidl {
            CoTaskMemFree(Some(pidl.cast()));
        }
        result
    }
}

pub fn icon(target: &str) -> Option<crate::icons::IconPixels> {
    let _com = Apartment::enter().ok()?;
    unsafe {
        let factory: IShellItemImageFactory = item(target).ok()?.cast().ok()?;
        let bitmap = factory
            .GetImage(
                SIZE { cx: 64, cy: 64 },
                SIIGBF_ICONONLY | SIIGBF_SCALEUP | SIIGBF_ICONBACKGROUND,
            )
            .ok()?;
        // Read the bitmap on this same thread, then always release the HBITMAP.
        let result = crate::icons::windows_bitmap(bitmap.0);
        windows_sys::Win32::Graphics::Gdi::DeleteObject(bitmap.0);
        result
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn packaged_app_ids_are_resolved_in_apps_folder() {
        assert_eq!(
            super::parsing_name("shellitem:Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"),
            "shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"
        );
        for target in [
            "C:\\Apps\\example.exe",
            "shell:AppsFolder",
            "https://example.com",
        ] {
            assert_eq!(super::parsing_name(target), target);
        }
        for id in [
            "C:\\Apps\\example.exe",
            "::{1234}\\item",
            "shell:AppsFolder\\item",
        ] {
            assert_eq!(super::parsing_name(&format!("shellitem:{id}")), id);
        }
    }

    #[test]
    fn registered_packaged_apps_resolve_and_supply_icons() {
        let apps = super::applications().expect("Windows AppsFolder must be enumerable");
        // The previous catalog test could pass using only desktop app icons,
        // masking broken resolution of every packaged AppUserModelID.
        for (name, target) in apps.iter().filter(|(_, path)| {
            let target = path.to_string_lossy();
            target.starts_with(super::ITEM_PREFIX) && target.contains('!')
        }) {
            let _com = super::Apartment::enter().unwrap();
            unsafe {
                super::item(&target.to_string_lossy())
                    .unwrap_or_else(|e| panic!("Cannot resolve packaged app {name}: {e}"));
            }
        }
        if let Some((_, target)) = apps.iter().find(|(_, path)| {
            path.to_string_lossy()
                .contains("Microsoft.WindowsCalculator_")
        }) {
            assert!(
                super::icon(&target.to_string_lossy()).is_some(),
                "Calculator must supply a native icon"
            );
        }
    }

    #[test]
    fn windows_registered_catalog_and_native_icon_work_without_start_menu_scanning() {
        let apps = super::applications().expect("Windows AppsFolder must be enumerable");
        assert!(!apps.is_empty(), "Windows Shell catalog unexpectedly empty");
        assert!(apps
            .iter()
            .all(|(_, p)| p.to_string_lossy().starts_with(super::ITEM_PREFIX)));
        assert!(
            apps.iter()
                .take(24)
                .any(|(_, p)| super::icon(&p.to_string_lossy()).is_some_and(|i| i
                    .rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|p| p[3] > 0))),
            "No native app icons could be extracted from the registered catalog"
        );
    }
}
