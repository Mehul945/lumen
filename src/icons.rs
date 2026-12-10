//! Application icons are resolved on the icon worker, never during a search.
//! The cache stores at most 128 64px premultiplied RGBA images (2 MiB of pixels).
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

pub const ICON_SIZE: u32 = 64;
const CACHE_LIMIT: usize = 128;

#[derive(Clone)]
pub struct IconPixels {
    pub rgba: Vec<u8>,
}

struct Entry {
    used: u64,
    icon: Option<Arc<IconPixels>>,
}

#[derive(Default)]
pub struct IconCache {
    entries: HashMap<PathBuf, Entry>,
    clock: u64,
    #[cfg(target_os = "linux")]
    theme: Option<String>,
}

impl IconCache {
    pub fn clear(&mut self) {
        self.entries.clear();
        #[cfg(target_os = "linux")]
        {
            self.theme = None;
        }
    }
    pub fn load(&mut self, app: &Path) -> Option<Arc<IconPixels>> {
        self.clock = self.clock.wrapping_add(1);
        if let Some(entry) = self.entries.get_mut(app) {
            entry.used = self.clock;
            return entry.icon.clone();
        }
        #[cfg(target_os = "linux")]
        let icon = {
            let theme = self.theme.get_or_insert_with(linux::default_theme);
            linux::load(app, theme)
        };
        #[cfg(windows)]
        let icon = windows::load(app);
        #[cfg(not(any(target_os = "linux", windows)))]
        let icon: Option<IconPixels> = None;
        let icon = icon.map(Arc::new);
        if self.entries.len() >= CACHE_LIMIT {
            if let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, e)| e.used)
                .map(|(p, _)| p.clone())
            {
                self.entries.remove(&oldest);
            }
        }
        self.entries.insert(
            app.into(),
            Entry {
                used: self.clock,
                icon: icon.clone(),
            },
        );
        icon
    }
}

#[cfg(target_os = "linux")]
pub mod linux {
    use super::*;
    use std::{
        fs::File,
        io::{Cursor, Read},
    };

    fn read_bounded(path: &Path, limit: usize) -> Option<Vec<u8>> {
        let file = File::open(path).ok()?;
        if file.metadata().ok()?.len() > limit as u64 {
            return None;
        }
        let mut bytes = Vec::new();
        file.take(limit as u64 + 1).read_to_end(&mut bytes).ok()?;
        (bytes.len() <= limit).then_some(bytes)
    }

    pub fn desktop_icon(text: &str) -> Option<String> {
        let mut entry = false;
        let mut value = None;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                entry = line == "[Desktop Entry]";
                continue;
            }
            if entry {
                if let Some(icon) = line.strip_prefix("Icon=") {
                    let mut chars = icon.trim().chars();
                    let mut decoded = String::new();
                    while let Some(c) = chars.next() {
                        if c == '\\' {
                            match chars.next() {
                                Some('s') => decoded.push(' '),
                                Some('n') => decoded.push('\n'),
                                Some('t') => decoded.push('\t'),
                                Some('r') => decoded.push('\r'),
                                Some(c) => decoded.push(c),
                                None => {}
                            }
                        } else {
                            decoded.push(c);
                        }
                    }
                    if !decoded.is_empty() {
                        value = Some(decoded);
                    }
                }
            }
        }
        value
    }

    pub fn default_theme() -> String {
        if let Ok(theme) = std::env::var("LUMEN_ICON_THEME") {
            if !theme.trim().is_empty() {
                return theme;
            }
        }
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| crate::settings::home().join(".config"));
        for (file, section, key) in [
            ("kdeglobals", "[Icons]", "Theme="),
            ("gtk-3.0/settings.ini", "[Settings]", "gtk-icon-theme-name="),
            ("gtk-4.0/settings.ini", "[Settings]", "gtk-icon-theme-name="),
        ] {
            if let Some(bytes) = read_bounded(&config.join(file), 256 * 1024) {
                let text = String::from_utf8_lossy(&bytes);
                let mut inside = false;
                for line in text.lines().map(str::trim) {
                    if line.starts_with('[') {
                        inside = line == section;
                    } else if inside {
                        if let Some(value) = line.strip_prefix(key) {
                            let value = value.trim().trim_matches('"');
                            if !value.is_empty() {
                                return value.into();
                            }
                        }
                    }
                }
            }
        }
        // One lookup on the icon thread; no gsettings process is launched per result.
        freedesktop_icons::default_theme_gtk().unwrap_or_else(|| "hicolor".into())
    }

    pub fn resolve(app: &Path, theme: &str) -> Option<PathBuf> {
        let bytes = read_bounded(app, 256 * 1024)?;
        let name = desktop_icon(std::str::from_utf8(&bytes).ok()?)?;
        let path = PathBuf::from(&name);
        if path.is_absolute() {
            return path.is_file().then_some(path);
        }
        if name.contains('/') || name.contains('\\') {
            return None;
        }
        freedesktop_icons::lookup(&name)
            .with_theme(theme)
            .with_size(ICON_SIZE as u16)
            .find()
    }

    pub fn load(app: &Path, theme: &str) -> Option<IconPixels> {
        decode(&resolve(app, theme)?)
    }

    pub fn decode(path: &Path) -> Option<IconPixels> {
        let bytes = read_bounded(path, 4 * 1024 * 1024)?;
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
        {
            let options = resvg::usvg::Options {
                resources_dir: path.parent().map(Path::to_path_buf),
                ..Default::default()
            };
            let tree = resvg::usvg::Tree::from_data(&bytes, &options).ok()?;
            let size = tree.size();
            let scale = (ICON_SIZE as f32 / size.width()).min(ICON_SIZE as f32 / size.height());
            let mut pixmap = resvg::tiny_skia::Pixmap::new(ICON_SIZE, ICON_SIZE)?;
            let transform = resvg::tiny_skia::Transform::from_row(
                scale,
                0.,
                0.,
                scale,
                (ICON_SIZE as f32 - size.width() * scale) / 2.,
                (ICON_SIZE as f32 - size.height() * scale) / 2.,
            );
            resvg::render(&tree, transform, &mut pixmap.as_mut());
            return Some(IconPixels {
                rgba: pixmap.data().to_vec(),
            });
        }
        let mut reader = image::io::Reader::new(Cursor::new(bytes))
            .with_guessed_format()
            .ok()?;
        let mut limits = image::io::Limits::default();
        limits.max_image_width = Some(2048);
        limits.max_image_height = Some(2048);
        limits.max_alloc = Some(16 * 1024 * 1024);
        reader.limits(limits);
        let image = reader
            .decode()
            .ok()?
            .thumbnail(ICON_SIZE, ICON_SIZE)
            .to_rgba8();
        let mut canvas = image::RgbaImage::new(ICON_SIZE, ICON_SIZE);
        image::imageops::overlay(
            &mut canvas,
            &image,
            ((ICON_SIZE - image.width()) / 2) as i64,
            ((ICON_SIZE - image.height()) / 2) as i64,
        );
        let mut rgba = canvas.into_raw();
        for p in rgba.as_chunks_mut::<4>().0 {
            for c in 0..3 {
                p[c] = ((p[c] as u16 * p[3] as u16 + 127) / 255) as u8;
            }
        }
        Some(IconPixels { rgba })
    }
}

// Drawing onto black and white handles both alpha icons and classic AND-mask icons.
#[cfg(any(windows, test))]
fn composite_pixels(black: &[u8], white: &[u8]) -> Vec<u8> {
    black
        .as_chunks::<4>()
        .0
        .iter()
        .zip(white.as_chunks::<4>().0.iter())
        .flat_map(|(b, w)| {
            let transparency = (0..3)
                .map(|c| w[c].saturating_sub(b[c]))
                .max()
                .unwrap_or(255);
            [b[2], b[1], b[0], 255 - transparency]
        })
        .collect()
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::{
        mem::{size_of, zeroed},
        os::windows::ffi::OsStrExt,
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::{
        Graphics::Gdi::*,
        System::Com::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    };

    pub fn load(path: &Path) -> Option<IconPixels> {
        if let Some(icon) = crate::windows_shell::icon(&path.to_string_lossy()) {
            return Some(icon);
        }
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: All Win32 handles stay on this worker and are released below.
        unsafe {
            let initialized = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) >= 0;
            let mut info: SHFILEINFOW = zeroed();
            let success = SHGetFileInfoW(
                wide.as_ptr(),
                0,
                &mut info,
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            ) != 0;
            let result = if success && !info.hIcon.is_null() {
                render(info.hIcon)
            } else {
                None
            };
            if !info.hIcon.is_null() {
                DestroyIcon(info.hIcon);
            }
            if initialized {
                CoUninitialize();
            }
            result
        }
    }

    unsafe fn render(icon: HICON) -> Option<IconPixels> {
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return None;
        }
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = ICON_SIZE as i32;
        info.bmiHeader.biHeight = -(ICON_SIZE as i32);
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() || bits.is_null() {
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            DeleteDC(dc);
            return None;
        }
        let old = SelectObject(dc, bitmap);
        let result = (|| {
            let pixels = std::slice::from_raw_parts_mut(
                bits.cast::<u8>(),
                (ICON_SIZE * ICON_SIZE * 4) as usize,
            );
            pixels.fill(0);
            if DrawIconEx(
                dc,
                0,
                0,
                icon,
                ICON_SIZE as i32,
                ICON_SIZE as i32,
                0,
                null_mut(),
                DI_NORMAL,
            ) == 0
            {
                return None;
            }
            GdiFlush();
            let black = pixels.to_vec();
            pixels.fill(255);
            if DrawIconEx(
                dc,
                0,
                0,
                icon,
                ICON_SIZE as i32,
                ICON_SIZE as i32,
                0,
                null_mut(),
                DI_NORMAL,
            ) == 0
            {
                return None;
            }
            GdiFlush();
            Some(IconPixels {
                rgba: composite_pixels(&black, pixels),
            })
        })();
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        result
    }
}

#[cfg(windows)]
pub(crate) unsafe fn windows_bitmap(bitmap: *mut std::ffi::c_void) -> Option<IconPixels> {
    use windows_sys::Win32::Graphics::Gdi::*;
    let mut object: BITMAP = std::mem::zeroed();
    if GetObjectW(
        bitmap,
        std::mem::size_of::<BITMAP>() as i32,
        (&mut object as *mut BITMAP).cast(),
    ) == 0
    {
        return None;
    }
    let (w, h) = (
        u32::try_from(object.bmWidth).ok()?,
        u32::try_from(object.bmHeight).ok()?,
    );
    if w == 0 || h == 0 || w > ICON_SIZE || h > ICON_SIZE {
        return None;
    }
    let dc = CreateCompatibleDC(std::ptr::null_mut());
    if dc.is_null() {
        return None;
    }
    let mut info: BITMAPINFO = std::mem::zeroed();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w as i32;
    info.bmiHeader.biHeight = -(h as i32);
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB;
    let mut bgra = vec![0u8; (w * h * 4) as usize];
    let lines = GetDIBits(
        dc,
        bitmap,
        0,
        h,
        bgra.as_mut_ptr().cast(),
        &mut info,
        DIB_RGB_COLORS,
    );
    DeleteDC(dc);
    if lines != h as i32 {
        return None;
    }
    let opaque = bgra.as_chunks::<4>().0.iter().all(|p| p[3] == 0);
    let mut rgba = vec![0u8; (ICON_SIZE * ICON_SIZE * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let src = ((y * w + x) * 4) as usize;
            let dst =
                (((y + (ICON_SIZE - h) / 2) * ICON_SIZE + x + (ICON_SIZE - w) / 2) * 4) as usize;
            rgba[dst..dst + 4].copy_from_slice(&[
                bgra[src + 2],
                bgra[src + 1],
                bgra[src],
                if opaque { 255 } else { bgra[src + 3] },
            ]);
        }
    }
    Some(IconPixels { rgba })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "linux")]
    #[test]
    fn desktop_entry_uses_main_icon_and_decodes_native_formats() {
        assert_eq!(
            linux::desktop_icon(
                "[Desktop Entry]\nIcon=my\\sapp\n[Desktop Action Edit]\nIcon=wrong\n"
            ),
            Some("my app".into())
        );
        let root = std::env::temp_dir().join(format!("lumen-icons-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let png = root.join("native.png");
        image::RgbaImage::from_pixel(16, 16, image::Rgba([200, 100, 50, 128]))
            .save(&png)
            .unwrap();
        let desktop = root.join("app.desktop");
        std::fs::write(
            &desktop,
            format!(
                "[Desktop Entry]\nIcon={}\n[Desktop Action Edit]\nIcon=wrong",
                png.display()
            ),
        )
        .unwrap();
        let mut cache = IconCache::default();
        let first = cache.load(&desktop).unwrap();
        let center = ((32 * ICON_SIZE + 32) * 4) as usize;
        assert_eq!(&first.rgba[center..center + 4], &[100, 50, 25, 128]);
        assert!(Arc::ptr_eq(&first, &cache.load(&desktop).unwrap()));
        let svg = root.join("native.svg");
        std::fs::write(&svg,r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="32"><rect width="64" height="32" fill="red"/></svg>"#).unwrap();
        let vector = linux::decode(&svg).unwrap();
        assert_eq!(&vector.rgba[center..center + 4], &[255, 0, 0, 255]);
        assert_eq!(&vector.rgba[..4], &[0, 0, 0, 0]);
        std::fs::write(&png, b"invalid image").unwrap();
        assert!(cache.load(&desktop).is_some());
        cache.clear();
        assert!(cache.load(&desktop).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn windows_composites_preserve_alpha_and_channel_order() {
        assert_eq!(
            composite_pixels(&[0, 0, 0, 0], &[255, 255, 255, 0]),
            vec![0, 0, 0, 0]
        );
        assert_eq!(
            composite_pixels(&[30, 20, 10, 0], &[30, 20, 10, 0]),
            vec![10, 20, 30, 255]
        );
        assert_eq!(
            composite_pixels(&[15, 10, 5, 0], &[142, 137, 132, 0]),
            vec![5, 10, 15, 128]
        );
    }
    #[test]
    fn negative_cache_is_bounded_and_resettable() {
        let mut cache = IconCache::default();
        for i in 0..300 {
            assert!(cache
                .load(Path::new(&format!("/missing/lumen-{i}.desktop")))
                .is_none());
        }
        assert_eq!(cache.entries.len(), CACHE_LIMIT);
        cache.clear();
        assert!(cache.entries.is_empty());
    }
}
