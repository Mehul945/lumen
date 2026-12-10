use crate::engine::Hit;
use std::{fs::File, io::Read, path::Path, process::Command};

pub fn open(hit: &Hit, reveal: bool) -> Result<(), String> {
    open_monitored(hit, reveal, |_| {})
}

pub fn open_monitored(
    hit: &Hit,
    reveal: bool,
    on_error: impl FnOnce(String) + Send + 'static,
) -> Result<(), String> {
    if matches!(hit.kind.as_str(), "Answer" | "Clipboard") {
        return copy(&hit.path);
    }
    #[cfg(windows)]
    {
        let _ = on_error;
        if !reveal {
            return crate::windows_shell::open(&hit.path);
        }
        if hit.path.starts_with(crate::windows_shell::ITEM_PREFIX) {
            return crate::windows_shell::open("shell:AppsFolder");
        }
        let mut child = Command::new("explorer.exe")
            .arg(format!("/select,{}", hit.path))
            .spawn()
            .map_err(|e| format!("Could not reveal: {e}"))?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let path = Path::new(&hit.path);
        let mut c = Command::new(if hit.kind == "App" && !reveal {
            "gio"
        } else {
            "xdg-open"
        });
        if hit.kind == "App" && !reveal {
            c.arg("launch").arg(path);
        } else if reveal {
            c.arg(path.parent().unwrap_or(path));
        } else {
            c.arg(&hit.path);
        }
        let mut cmd = c;
        // Reap children on a waiting thread so repeated launches do not create zombies.
        let mut child = cmd.spawn().map_err(|e| format!("Could not open: {e}"))?;
        std::thread::spawn(move || {
            match child.wait() {
            Ok(status) if !status.success()=>on_error(format!("The desktop launcher failed ({status}). Check your default browser or application association.")),
            Err(e)=>on_error(format!("Cannot check desktop launcher: {e}")),
            _=>{}
        }
        });
        Ok(())
    }
}

pub fn copy(text: &str) -> Result<(), String> {
    // X11 clipboard ownership must survive the callback.
    static CLIPBOARD: std::sync::OnceLock<std::sync::Mutex<Option<arboard::Clipboard>>> =
        std::sync::OnceLock::new();
    let mut slot = CLIPBOARD
        .get_or_init(|| std::sync::Mutex::new(None))
        .lock()
        .map_err(|e| e.to_string())?;
    if slot.is_none() {
        *slot = Some(arboard::Clipboard::new().map_err(|e| format!("Clipboard unavailable: {e}"))?);
    }
    slot.as_mut()
        .unwrap()
        .set_text(text.to_owned())
        .map_err(|e| format!("Clipboard unavailable: {e}"))
}

pub fn read_clipboard() -> Result<String, String> {
    let text = arboard::Clipboard::new()
        .and_then(|mut c| c.get_text())
        .map_err(|e| format!("Clipboard text unavailable: {e}"))?;
    Ok(text.chars().take(16_384).collect())
}

pub fn preview(hit: &Hit) -> String {
    if matches!(hit.kind.as_str(), "Answer" | "Web" | "Action" | "Clipboard") {
        return hit.detail.clone();
    }
    if hit.kind == "App" {
        return "Application\n\nEnter to launch this app.\nCtrl+O to show its location.".into();
    }
    let path = Path::new(&hit.path);
    let Ok(meta) = path.metadata() else {
        return "This item moved or is no longer accessible.".into();
    };
    if meta.is_dir() {
        let items = std::fs::read_dir(path)
            .ok()
            .map(|r| {
                r.filter_map(Result::ok)
                    .take(16)
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default();
        return format!("Folder\n\n{items}");
    }
    let ext = path
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if matches!(
        ext.as_str(),
        "txt"
            | "md"
            | "rs"
            | "toml"
            | "json"
            | "csv"
            | "log"
            | "yaml"
            | "yml"
            | "py"
            | "js"
            | "css"
            | "html"
            | "ini"
            | "desktop"
    ) {
        let mut buf = Vec::new();
        if File::open(path)
            .and_then(|f| f.take(4096).read_to_end(&mut buf))
            .is_ok()
        {
            return format!("{} bytes\n\n{}", meta.len(), String::from_utf8_lossy(&buf));
        }
    }
    format!("{} file\n{} bytes\n\nOpen with your default application.\nText preview is available for common text and code formats.",if ext.is_empty(){"Unknown"}else{&ext},meta.len())
}
