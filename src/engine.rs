use rusqlite::{params, Connection};
use std::{
    path::{Path, PathBuf},
    time::Instant,
};
use walkdir::{DirEntry, WalkDir};

#[derive(Clone, Debug)]
pub struct Hit {
    pub name: String,
    pub path: String,
    pub kind: String,
    pub detail: String,
    pub score: i64,
}

impl Hit {
    pub fn answer(name: String, detail: &str, value: String) -> Self {
        Self {
            name,
            path: value,
            kind: "Answer".into(),
            detail: detail.into(),
            score: 10000,
        }
    }
}

pub struct Index {
    conn: Connection,
}

impl Index {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA cache_size=-2048;
            CREATE TABLE IF NOT EXISTS entries (
                id INTEGER PRIMARY KEY, path TEXT UNIQUE NOT NULL,
                name TEXT NOT NULL, kind TEXT NOT NULL, seen INTEGER NOT NULL DEFAULT 0);
            CREATE INDEX IF NOT EXISTS entries_name ON entries(name COLLATE NOCASE);
            CREATE INDEX IF NOT EXISTS entries_kind_name ON entries(kind,name COLLATE NOCASE);
            CREATE VIRTUAL TABLE IF NOT EXISTS names USING fts5(name, content='entries', content_rowid='id', tokenize='trigram');
            CREATE TRIGGER IF NOT EXISTS entries_ai AFTER INSERT ON entries BEGIN
              INSERT INTO names(rowid,name) VALUES(new.id,new.name); END;
            CREATE TRIGGER IF NOT EXISTS entries_ad AFTER DELETE ON entries BEGIN
              INSERT INTO names(names,rowid,name) VALUES('delete',old.id,old.name); END;
            DROP TRIGGER IF EXISTS entries_au;
            CREATE TRIGGER entries_au AFTER UPDATE OF name ON entries WHEN old.name != new.name BEGIN
              INSERT INTO names(names,rowid,name) VALUES('delete',old.id,old.name);
              INSERT INTO names(rowid,name) VALUES(new.id,new.name); END;
            CREATE TABLE IF NOT EXISTS usage(path TEXT PRIMARY KEY, count INTEGER NOT NULL DEFAULT 0);")?;
        // SQLite LIKE folds ASCII only, so a Rust-lowercased copy serves LIKE passes.
        let has_fold: bool = conn.query_row(
            "SELECT count(*) FROM pragma_table_info('entries') WHERE name='name_fold'",
            [],
            |r| r.get::<_, i64>(0).map(|n| n > 0),
        )?;
        if !has_fold {
            conn.execute_batch(
                "ALTER TABLE entries ADD COLUMN name_fold TEXT NOT NULL DEFAULT '';",
            )?;
        }
        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS entries_fold ON entries(name_fold COLLATE NOCASE);",
        )?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        Ok(Self { conn })
    }

    /// A second connection for searches. WAL lets it read the last committed
    /// index while a rebuild transaction runs on the writer connection.
    pub fn open_reader(path: &Path) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        Ok(Self { conn })
    }

    /// Streaming traversal: file contents and the complete tree never enter RAM.
    /// A transaction rolls back on failure, retaining the previous complete index.
    pub fn rebuild(&mut self, root: &Path) -> Result<(usize, usize, u128), String> {
        if !root.is_dir() {
            return Err("Choose an existing, readable folder".into());
        }
        let start = Instant::now();
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        tx.execute("UPDATE entries SET seen=0", [])
            .map_err(|e| e.to_string())?;
        let mut count = 0;
        let mut skipped = 0;
        {
            let mut insert = tx
                .prepare(
                    "INSERT INTO entries(path,name,kind,seen,name_fold) VALUES(?1,?2,?3,1,?4)
                ON CONFLICT(path) DO UPDATE SET seen=1,name=excluded.name,kind=excluded.kind,name_fold=excluded.name_fold",
                )
                .map_err(|e| e.to_string())?;
            for entry in WalkDir::new(root)
                .follow_links(false)
                .into_iter()
                .filter_entry(allowed)
            {
                match entry {
                    Ok(e) if e.depth() > 0 && !e.file_type().is_symlink() => {
                        let name = e.file_name().to_string_lossy();
                        insert
                            .execute(params![
                                e.path().to_string_lossy(),
                                name,
                                if e.file_type().is_dir() {
                                    "Folder"
                                } else {
                                    "File"
                                },
                                name.to_lowercase()
                            ])
                            .map_err(|e| e.to_string())?;
                        count += 1;
                    }
                    Err(_) => skipped += 1,
                    _ => {}
                }
            }
            for (name, path) in applications() {
                insert
                    .execute(params![
                        path.to_string_lossy(),
                        name,
                        "App",
                        name.to_lowercase()
                    ])
                    .map_err(|e| e.to_string())?;
                count += 1;
            }
        }
        tx.execute("DELETE FROM entries WHERE seen=0", [])
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        // A large initial transaction otherwise leaves a duplicate index-sized
        // WAL on disk until shutdown. No other connection uses this index.
        self.conn
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .map_err(|e| e.to_string())?;
        Ok((count, skipped, start.elapsed().as_millis()))
    }

    pub fn update_path(&mut self, root: &Path, path: &Path) -> rusqlite::Result<()> {
        if !path.starts_with(root) {
            return Ok(());
        }
        if path.strip_prefix(root).ok().is_some_and(|p| {
            p.components()
                .any(|c| excluded(&c.as_os_str().to_string_lossy()))
        }) {
            return Ok(());
        }
        if path.exists() {
            if path
                .symlink_metadata()
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(true)
            {
                return Ok(());
            }
            for e in WalkDir::new(path)
                .follow_links(false)
                .into_iter()
                .filter_entry(allowed)
                .filter_map(Result::ok)
            {
                // The search folder itself is never an entry (matches rebuild).
                if e.file_type().is_symlink() || (e.depth() == 0 && path == root) {
                    continue;
                }
                let name = e.file_name().to_string_lossy();
                self.conn.execute(
                    "INSERT INTO entries(path,name,kind,seen,name_fold) VALUES(?1,?2,?3,1,?4)
                    ON CONFLICT(path) DO UPDATE SET name=excluded.name,kind=excluded.kind,seen=1,name_fold=excluded.name_fold",
                    params![
                        e.path().to_string_lossy(),
                        name,
                        if e.file_type().is_dir() {
                            "Folder"
                        } else {
                            "File"
                        },
                        name.to_lowercase()
                    ],
                )?;
            }
        } else {
            let p = path.to_string_lossy();
            let prefix = format!("{}{}", p, std::path::MAIN_SEPARATOR);
            self.conn.execute(
                "DELETE FROM entries WHERE path=?1 OR substr(path,1,length(?2))=?2",
                params![p, prefix],
            )?;
        }
        Ok(())
    }

    pub fn record(&self, path: &str) -> rusqlite::Result<()> {
        self.conn.execute("INSERT INTO usage(path,count) VALUES(?1,1) ON CONFLICT(path) DO UPDATE SET count=count+1", [path])?;
        Ok(())
    }

    pub fn count(&self) -> usize {
        self.conn
            .query_row("SELECT count(*) FROM entries", [], |r| r.get::<_, i64>(0))
            .unwrap_or(0) as usize
    }

    pub fn search(&self, query: &str, kind: &str) -> rusqlite::Result<Vec<Hit>> {
        let q: String = query
            .trim()
            .chars()
            .take(128)
            .collect::<String>()
            .to_lowercase();
        let kind = if kind == "All" { "" } else { kind };
        let mut hits = Vec::new();
        if q.is_empty() {
            let mut stmt = self.conn.prepare("SELECT e.name,e.path,e.kind,u.count FROM usage u JOIN entries e ON u.path=e.path WHERE (?1='' OR e.kind=?1) ORDER BY u.count DESC LIMIT 20")?;
            for row in stmt.query_map([kind], row_hit)? {
                hits.push(row?);
            }
            let default_kind = if kind.is_empty() { "App" } else { kind };
            let mut stmt=self.conn.prepare("SELECT name,path,kind,0 FROM entries WHERE kind=?1 ORDER BY name COLLATE NOCASE LIMIT 40")?;
            for row in stmt.query_map([default_kind], row_hit)? {
                let h = row?;
                if !hits.iter().any(|x| x.path == h.path) {
                    hits.push(h);
                }
            }
            if hits.is_empty() {
                let mut stmt=self.conn.prepare("SELECT name,path,kind,0 FROM entries WHERE (?1='' OR kind=?1) ORDER BY name COLLATE NOCASE LIMIT 40")?;
                for row in stmt.query_map([kind], row_hit)? {
                    hits.push(row?);
                }
            }
        } else {
            // Prefer a bounded indexed prefix pass, then a bounded trigram pass.
            // Rank candidates in Rust rather than sorting all disk matches.
            let escaped = q.replace('!', "!!").replace('%', "!%").replace('_', "!_");
            let prefix = format!("{escaped}%");
            let mut stmt=self.conn.prepare("SELECT e.name,e.path,e.kind,coalesce(u.count,0) FROM entries e LEFT JOIN usage u ON u.path=e.path WHERE (e.name LIKE ?1 ESCAPE '!' OR e.name_fold LIKE ?1 ESCAPE '!') AND (?2='' OR e.kind=?2) LIMIT 64")?;
            for row in stmt.query_map(params![prefix, kind], row_hit)? {
                hits.push(row?);
            }
            let literal = format!(
                "%{}%",
                q.replace('!', "!!").replace('%', "!%").replace('_', "!_")
            );
            // ESCAPE disables trigram optimization, so use MATCH for literal terms.
            if q.chars().count() >= 3 {
                let phrase = format!("\"{}\"", q.replace('"', "\"\""));
                let mut stmt = self.conn.prepare("SELECT e.name,e.path,e.kind,coalesce(u.count,0) FROM names JOIN entries e ON e.id=names.rowid LEFT JOIN usage u ON u.path=e.path WHERE names MATCH ?1 AND (?2='' OR e.kind=?2) LIMIT 512")?;
                for row in stmt.query_map(params![phrase, kind], row_hit)? {
                    let h = row?;
                    if !hits.iter().any(|x| x.path == h.path) {
                        hits.push(h);
                    }
                }
            } else {
                let mut stmt = self.conn.prepare("SELECT e.name,e.path,e.kind,coalesce(u.count,0) FROM entries e LEFT JOIN usage u ON u.path=e.path WHERE (e.name LIKE ?1 ESCAPE '!' OR e.name_fold LIKE ?1 ESCAPE '!') AND (?2='' OR e.kind=?2) LIMIT 512")?;
                for row in stmt.query_map(params![literal, kind], row_hit)? {
                    let h = row?;
                    if !hits.iter().any(|x| x.path == h.path) {
                        hits.push(h);
                    }
                }
            }
            if hits.is_empty() {
                let pattern = format!(
                    "%{}%",
                    q.chars()
                        .map(|c| match c {
                            '%' => "!%".into(),
                            '_' => "!_".into(),
                            '!' => "!!".into(),
                            _ => c.to_string(),
                        })
                        .collect::<Vec<_>>()
                        .join("%")
                );
                let mut stmt = self.conn.prepare("SELECT e.name,e.path,e.kind,coalesce(u.count,0) FROM entries e LEFT JOIN usage u ON u.path=e.path WHERE (e.name LIKE ?1 ESCAPE '!' OR e.name_fold LIKE ?1 ESCAPE '!') AND (?2='' OR e.kind=?2) LIMIT 512")?;
                for row in stmt.query_map(params![pattern, kind], row_hit)? {
                    let h = row?;
                    if !hits.iter().any(|x| x.path == h.path) {
                        hits.push(h);
                    }
                }
            }
            if kind.is_empty() || kind == "App" {
                let mut stmt=self.conn.prepare("SELECT e.name,e.path,e.kind,coalesce(u.count,0) FROM entries e LEFT JOIN usage u ON u.path=e.path WHERE e.kind='App' LIMIT 4096")?;
                for row in stmt.query_map([], row_hit)? {
                    let h = row?;
                    if app_matches(&h.name, &q) && !hits.iter().any(|x| x.path == h.path) {
                        hits.push(h);
                    }
                }
            }
            for hit in &mut hits {
                hit.score += rank(&hit.name, &q);
                if hit.kind == "App" {
                    hit.score += 10_000;
                }
            }
            hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.name.cmp(&b.name)));
        }
        if q.is_empty() && kind.is_empty() {
            hits.sort_by_key(|h| h.kind != "App");
        }
        hits.truncate(40);
        Ok(hits)
    }
}

fn row_hit(r: &rusqlite::Row<'_>) -> rusqlite::Result<Hit> {
    let path: String = r.get(1)?;
    Ok(Hit {
        name: r.get(0)?,
        detail: path.clone(),
        path,
        kind: r.get(2)?,
        score: r.get::<_, i64>(3)?.min(50) * 2,
    })
}

pub fn rank(name: &str, q: &str) -> i64 {
    let n = name.to_lowercase();
    if n == q {
        2000
    } else if n.starts_with(q) {
        1400 - n.len().min(200) as i64
    } else if n.contains(q) {
        1000 - n.len().min(200) as i64
    } else {
        300 - n.len().min(200) as i64
    }
}

pub fn excluded(n: &str) -> bool {
    n.starts_with('.')
        || matches!(
            n,
            "node_modules"
                | "target"
                | "build"
                | "dist"
                | "vendor"
                | "__pycache__"
                | "AppData"
                | "Windows"
                | "ProgramData"
        )
}
fn allowed(e: &DirEntry) -> bool {
    e.depth() == 0 || !excluded(&e.file_name().to_string_lossy())
}

pub fn applications() -> Vec<(String, PathBuf)> {
    let mut roots = Vec::new();
    #[cfg(windows)]
    for var in ["APPDATA", "PROGRAMDATA"] {
        if let Some(p) = std::env::var_os(var) {
            roots.push(PathBuf::from(p).join("Microsoft/Windows/Start Menu/Programs"));
        }
    }
    #[cfg(not(windows))]
    {
        let local = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| crate::settings::home().join(".local/share"));
        roots.push(local.join("applications"));
        for p in std::env::var("XDG_DATA_DIRS")
            .unwrap_or_else(|_| "/usr/local/share:/usr/share".into())
            .split(':')
        {
            roots.push(PathBuf::from(p).join("applications"));
        }
    }
    #[cfg(windows)]
    let mut apps = crate::windows_shell::applications().unwrap_or_default();
    #[cfg(windows)]
    let catalog_names: std::collections::HashSet<String> =
        apps.iter().map(|(n, _)| n.to_lowercase()).collect();
    #[cfg(not(windows))]
    let mut apps = Vec::new();
    #[cfg(not(windows))]
    let mut known = std::collections::HashSet::new();
    for root in roots {
        for e in WalkDir::new(root)
            .max_depth(6)
            .into_iter()
            .filter_map(Result::ok)
        {
            if !e.file_type().is_file() {
                continue;
            }
            let ext = e
                .path()
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            #[cfg(windows)]
            if matches!(ext.as_str(), "lnk" | "exe" | "url") {
                if catalog_names.contains(
                    &e.path()
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_lowercase(),
                ) {
                    continue;
                }
                apps.push((
                    e.path()
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into(),
                    e.path().into(),
                ));
            }
            #[cfg(not(windows))]
            if ext == "desktop" {
                let id = e.file_name().to_string_lossy().into_owned();
                if !known.insert(id) {
                    continue;
                }
                if let Ok(s) = std::fs::read_to_string(e.path()) {
                    let mut section = false;
                    let mut name = None;
                    let mut hidden = false;
                    for line in s.lines() {
                        if line.starts_with('[') {
                            section = line == "[Desktop Entry]";
                            continue;
                        }
                        if !section {
                            continue;
                        }
                        if let Some(n) = line.strip_prefix("Name=") {
                            name = Some(n.to_owned());
                        }
                        if matches!(line, "Hidden=true" | "NoDisplay=true") {
                            hidden = true;
                        }
                    }
                    if !hidden {
                        if let Some(name) = name {
                            apps.push((name, e.path().into()));
                        }
                    }
                }
            }
        }
    }
    apps
}

/// Brand aliases and separate words apply to apps only; filenames retain literal
/// SQL escaping and the bounded trigram search path.
fn app_terms(value: &str) -> Vec<String> {
    let lower = value.to_lowercase();
    let mut terms: Vec<String> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    if terms.len() > 1 && matches!(terms[0].as_str(), "microsoft" | "ms") {
        terms.remove(0);
    }
    if terms.len() == 1 && terms[0] == "msteams" {
        terms[0] = "teams".into();
    }
    terms
}
pub fn app_matches(name: &str, query: &str) -> bool {
    let name = app_terms(name);
    let query = app_terms(query);
    !query.is_empty() && query.iter().all(|q| name.iter().any(|n| n.starts_with(q)))
}
