use crate::engine::Hit;

pub fn answer(query: &str) -> Option<Hit> {
    let q = query.trim();
    if q.len() > 256 {
        return None;
    }
    let parts: Vec<_> = q.split_whitespace().collect();
    if parts.len() == 4 && matches!(parts[2], "in" | "to") {
        let value: f64 = parts[0].parse().ok()?;
        let from = unit(parts[1])?;
        let to = unit(parts[3])?;
        if from.0 != to.0 || !value.is_finite() {
            return None;
        }
        let result = (value * from.1 + from.2 - to.2) / to.1;
        return Some(Hit::answer(
            format!("{} {}", number(result), parts[3]),
            "Unit conversion",
            number(result),
        ));
    }
    let explicit = q.starts_with('=');
    let expr = q.strip_prefix('=').unwrap_or(q).trim();
    if !expr.chars().any(|c| c.is_ascii_digit()) || !expr.chars().any(|c| "+-*/^%".contains(c)) {
        return None;
    }
    // Dates and IDs such as 2024-01-05 or 05/01/2024 are searches, not sums;
    // a leading '=' still forces the calculator.
    if !explicit && looks_like_identifier(expr) {
        return None;
    }
    let result = meval::eval_str(expr).ok()?;
    if !result.is_finite() {
        return None;
    }
    Some(Hit::answer(
        number(result),
        "Calculator · Enter to copy",
        number(result),
    ))
}

fn looks_like_identifier(expr: &str) -> bool {
    let dashed =
        expr.chars().all(|c| c.is_ascii_digit() || c == '-') && expr.matches('-').count() >= 2;
    let leading_zero = expr
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .any(|t| t.len() > 1 && t.starts_with('0') && !t.starts_with("0."));
    dashed || leading_zero
}

fn number(n: f64) -> String {
    if n.abs() >= 1e12 || (n != 0.0 && n.abs() < 1e-6) {
        return format!("{n:.6e}");
    }
    format!("{n:.8}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

fn unit(u: &str) -> Option<(&'static str, f64, f64)> {
    Some(match u.to_lowercase().as_str() {
        "mm" => ("length", 0.001, 0.0),
        "cm" => ("length", 0.01, 0.0),
        "m" => ("length", 1.0, 0.0),
        "km" => ("length", 1000.0, 0.0),
        "in" => ("length", 0.0254, 0.0),
        "ft" => ("length", 0.3048, 0.0),
        "mi" => ("length", 1609.344, 0.0),
        "g" => ("mass", 1.0, 0.0),
        "kg" => ("mass", 1000.0, 0.0),
        "lb" => ("mass", 453.59237, 0.0),
        "oz" => ("mass", 28.349523125, 0.0),
        "c" | "°c" => ("temp", 1.0, 273.15),
        "f" | "°f" => ("temp", 5.0 / 9.0, 255.3722222222222),
        "k" => ("temp", 1.0, 0.0),
        "s" => ("time", 1.0, 0.0),
        "min" => ("time", 60.0, 0.0),
        "h" => ("time", 3600.0, 0.0),
        "day" => ("time", 86400.0, 0.0),
        _ => return None,
    })
}

pub fn web(query: &str) -> Hit {
    let q = query.strip_prefix('?').unwrap_or(query).trim();
    let encoded: String = q
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    Hit {
        name: format!("Search the web for “{q}”"),
        path: format!("https://duckduckgo.com/?q={encoded}"),
        kind: "Web".into(),
        detail: "Opens in your default browser".into(),
        score: -1000,
    }
}

pub fn local_actions(query: &str) -> Vec<Hit> {
    let q = query.trim().to_lowercase();
    let mut hits: Vec<_> = [
        (
            "settings",
            "Search settings",
            "Preferences · Choose your search folder",
            "st",
        ),
        (
            "reindex",
            "Reindex files",
            "Index · Refresh files and applications",
            "re",
        ),
        (
            "folder",
            "Open search folder",
            "Files · Open the indexed folder",
            "sf",
        ),
        (
            "about",
            "About Lumen",
            "Information · Version and attribution",
            "ab",
        ),
        (
            "hide",
            "Hide Lumen",
            "Window · Keep running in the background",
            "hi",
        ),
        (
            "quit",
            "Quit Lumen",
            "Application · Stop the background process",
            "qt",
        ),
    ]
    .into_iter()
    .filter(|(_, name, detail, key)| {
        q.is_empty()
            || *key == q
            || name.to_lowercase().contains(&q)
            || detail.to_lowercase().contains(&q)
    })
    .map(|(id, name, detail, _)| Hit {
        name: name.into(),
        path: format!("lumen:{id}"),
        kind: "Action".into(),
        detail: detail.into(),
        score: 1000,
    })
    .collect();
    hits.sort_by_key(|h| action_key(&h.path) != q);
    hits
}

pub fn action_key(path: &str) -> &'static str {
    match path {
        "lumen:settings" => "st",
        "lumen:reindex" => "re",
        "lumen:folder" => "sf",
        "lumen:about" => "ab",
        "lumen:hide" => "hi",
        "lumen:quit" => "qt",
        _ => "",
    }
}

pub fn clipboard_hits(text: &str, query: &str) -> Vec<Hit> {
    if text.is_empty() || !text.to_lowercase().contains(&query.trim().to_lowercase()) {
        return vec![];
    }
    let name = text
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("Clipboard text")
        .chars()
        .take(100)
        .collect();
    vec![Hit {
        name,
        path: text.into(),
        kind: "Clipboard".into(),
        detail: format!("Current text clipboard\n\n{text}"),
        score: 1000,
    }]
}
