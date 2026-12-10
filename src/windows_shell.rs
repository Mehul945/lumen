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

unsafe fn item(target: &str) -> windows::core::Result<IShellItem> {
    SHCreateItemFromParsingName(
        &HSTRING::from(target.strip_prefix(ITEM_PREFIX).unwrap_or(target)),
        None,
    )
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
