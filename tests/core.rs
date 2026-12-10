use lumen::{
    actions,
    engine::{rank, Index},
    quick,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn local_action_keys_are_explicit_and_exact_matches_rank_first() {
    let hits = quick::local_actions("re");
    assert_eq!(hits[0].path, "lumen:reindex");
    assert_eq!(quick::local_actions("st")[0].path, "lumen:settings");
    assert_eq!(quick::action_key("lumen:unknown"), "");
    assert!(quick::local_actions("unrecognized command").is_empty());
    assert!(quick::local_actions("")
        .iter()
        .all(|h| h.kind == "Action" && h.path.starts_with("lumen:")));
}

#[test]
fn current_clipboard_view_filters_text_without_creating_history() {
    assert!(quick::clipboard_hits("", "").is_empty());
    assert!(quick::clipboard_hits("A local note", "missing").is_empty());
    let hits = quick::clipboard_hits("A local note\nSecond line", "LOCAL");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].name, "A local note");
    assert_eq!(hits[0].path, "A local note\nSecond line");
    assert_eq!(hits[0].kind, "Clipboard");
}

struct Fixture(PathBuf);

#[test]
fn registered_apps_are_prioritized_and_brand_aliases_survive_file_crowding() {
    let folder = Fixture::new();
    let db = folder.0.join("apps.db");
    let index = Index::open(&db).unwrap();
    let mut connection = rusqlite::Connection::open(&db).unwrap();
    let transaction = connection.transaction().unwrap();
    for i in 0..700 {
        transaction
            .execute(
                "INSERT INTO entries(path,name,kind) VALUES(?1,?2,'File')",
                rusqlite::params![format!("file:{i}"), format!("Teams report {i:04}.txt")],
            )
            .unwrap();
    }
    transaction
        .execute(
            "INSERT INTO entries(path,name,kind) VALUES('shellitem:teams','Microsoft Teams','App')",
            [],
        )
        .unwrap();
    transaction.execute("INSERT INTO entries(path,name,kind) VALUES('shellitem:teams-personal','Teams (personal)','App')",[]).unwrap();
    transaction
        .execute("INSERT INTO usage(path,count) VALUES('file:0',10000)", [])
        .unwrap();
    transaction.commit().unwrap();
    for query in ["teams", "ms teams", "microsoft teams", "msteams", "TEAMS"] {
        let results = index.search(query, "All").unwrap();
        assert_eq!(results[0].kind, "App", "{query}");
        assert!(
            results.iter().any(|h| h.path == "shellitem:teams"),
            "{query}"
        );
    }
    assert_eq!(index.search("", "All").unwrap()[0].kind, "App");
    assert!(lumen::engine::app_matches(
        "Visual Studio Code",
        "visual code"
    ));
    assert!(!lumen::engine::app_matches("Password Manager", "ms word"));
    assert!(index.search("ms teams", "File").unwrap().is_empty());
}

#[test]
fn web_queries_preserve_unicode_and_encode_shell_characters() {
    let hit = quick::web("? café & rust #1");
    assert_eq!(hit.kind, "Web");
    assert_eq!(
        hit.path,
        "https://duckduckgo.com/?q=caf%C3%A9%20%26%20rust%20%231"
    );
}
impl Fixture {
    fn new() -> Self {
        static ID: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "lumen-test-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn file(&self, name: &str, text: &str) {
        let p = self.0.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn persistence_exclusions_and_literal_sql_characters() {
    let f = Fixture::new();
    let db = Fixture::new();
    f.file("Project Budget.md", "hello");
    f.file("100%_done.txt", "literal");
    f.file(".secrets/token.txt", "skip");
    f.file("node_modules/lots.js", "skip");
    let file = db.0.join("index.db");
    {
        let mut index = Index::open(&file).unwrap();
        index.rebuild(&f.0).unwrap();
        assert_eq!(
            index.search("budget", "File").unwrap()[0].name,
            "Project Budget.md"
        );
        assert!(index.search("token", "File").unwrap().is_empty());
        assert!(index.search("lots", "File").unwrap().is_empty());
        assert_eq!(index.search("%", "File").unwrap().len(), 1);
        assert!(index.search("' OR 1=1 --", "File").unwrap().is_empty());
        assert_eq!(
            index.search("100%_", "File").unwrap()[0].name,
            "100%_done.txt"
        );
    }
    let index = Index::open(&file).unwrap();
    assert_eq!(index.search("budget", "File").unwrap().len(), 1);
}

#[test]
fn live_creation_rename_deletion_and_rebuild() {
    let f = Fixture::new();
    let mut index = Index::open(std::path::Path::new(":memory:")).unwrap();
    index.rebuild(&f.0).unwrap();
    f.file("Reports/Annual.txt", "report");
    index.update_path(&f.0, &f.0.join("Reports")).unwrap();
    assert_eq!(index.search("Annual", "File").unwrap().len(), 1);
    // Native separators, as watcher events deliver them (a "/" join on
    // Windows would not match the indexed "\" path).
    let reports = f.0.join("Reports");
    std::fs::rename(reports.join("Annual.txt"), reports.join("Revised.txt")).unwrap();
    index
        .update_path(&f.0, &reports.join("Annual.txt"))
        .unwrap();
    index
        .update_path(&f.0, &reports.join("Revised.txt"))
        .unwrap();
    assert!(index.search("Annual", "File").unwrap().is_empty());
    assert_eq!(index.search("Revised", "File").unwrap().len(), 1);
    std::fs::remove_dir_all(f.0.join("Reports")).unwrap();
    index.update_path(&f.0, &f.0.join("Reports")).unwrap();
    assert!(index.search("Revised", "File").unwrap().is_empty());
    f.file("Fresh.md", "new");
    index.rebuild(&f.0).unwrap();
    assert_eq!(index.search("Fresh", "File").unwrap().len(), 1);
    // An event for the search folder itself never adds it as a result.
    let before = index.count();
    index.update_path(&f.0, &f.0).unwrap();
    assert_eq!(index.count(), before);
}

#[test]
fn short_queries_fold_non_ascii_case() {
    let f = Fixture::new();
    f.file("Über.txt", "x");
    let mut index = Index::open(std::path::Path::new(":memory:")).unwrap();
    index.rebuild(&f.0).unwrap();
    assert_eq!(index.search("üb", "File").unwrap()[0].name, "Über.txt");
}

#[test]
fn ranking_fuzzy_filters_and_usage() {
    let f = Fixture::new();
    f.file("budget.md", "");
    f.file("my budget report.md", "");
    f.file("big-long-document.txt", "");
    let mut index = Index::open(std::path::Path::new(":memory:")).unwrap();
    index.rebuild(&f.0).unwrap();
    assert!(rank("budget", "budget") > rank("budget.md", "budget"));
    assert_eq!(index.search("budget", "File").unwrap()[0].name, "budget.md");
    assert_eq!(
        index.search("bld", "File").unwrap()[0].name,
        "big-long-document.txt"
    );
    assert!(index.search("budget", "Folder").unwrap().is_empty());
    index
        .record(&f.0.join("my budget report.md").to_string_lossy())
        .unwrap();
    assert_eq!(
        index.search("", "File").unwrap()[0].name,
        "my budget report.md"
    );
}

#[test]
fn arithmetic_conversions_and_safe_limits() {
    assert_eq!(quick::answer("(24 + 6) * 7").unwrap().name, "210");
    assert_eq!(quick::answer("= 2 ^ 8").unwrap().name, "256");
    assert_eq!(quick::answer("10 km to m").unwrap().name, "10000 m");
    assert_eq!(quick::answer("32 f to c").unwrap().name, "0 c");
    assert!(quick::answer("1 kg to km").is_none());
    assert!(quick::answer("1 / 0").is_none());
    assert!(quick::answer(&"1+".repeat(200)).is_none());
    assert!(quick::answer("2024-01-05").is_none());
    assert!(quick::answer("05/01/2024").is_none());
    assert_eq!(quick::answer("= 2024-1-5").unwrap().name, "2018");
    assert_eq!(quick::answer("10 - 3").unwrap().name, "7");
    assert_eq!(quick::answer("0.5 * 4").unwrap().name, "2");
    assert!(quick::web("? café & cats")
        .path
        .ends_with("caf%C3%A9%20%26%20cats"));
}

#[test]
fn preview_is_bounded_and_binary_is_not_decoded() {
    let f = Fixture::new();
    f.file("large.txt", &"a".repeat(10000));
    f.file("binary.png", "\0xx");
    let mut index = Index::open(std::path::Path::new(":memory:")).unwrap();
    index.rebuild(&f.0).unwrap();
    let hit = index.search("large", "File").unwrap().remove(0);
    let preview = actions::preview(&hit);
    assert!(preview.len() < 4200);
    assert!(preview.contains("10000 bytes"));
    let hit = index.search("binary", "File").unwrap().remove(0);
    assert!(!actions::preview(&hit).contains('\0'));
}

#[test]
fn invalid_root_does_not_destroy_existing_index() {
    let f = Fixture::new();
    f.file("Keep.txt", "keep");
    let mut index = Index::open(std::path::Path::new(":memory:")).unwrap();
    index.rebuild(&f.0).unwrap();
    assert!(index.rebuild(&f.0.join("missing")).is_err());
    assert_eq!(index.search("Keep", "File").unwrap().len(), 1);
}

#[test]
fn exact_prefix_is_not_lost_behind_large_substring_candidate_set() {
    let f = Fixture::new();
    for i in 0..600 {
        f.file(&format!("a report budget {i:04}.txt"), "");
    }
    f.file("budget", "exact");
    let mut index = Index::open(std::path::Path::new(":memory:")).unwrap();
    index.rebuild(&f.0).unwrap();
    assert_eq!(index.search("budget", "File").unwrap()[0].name, "budget");
    assert!(index.search("not-present", "File").unwrap().is_empty());
}

#[cfg(unix)]
#[test]
fn does_not_follow_symlinks() {
    let f = Fixture::new();
    let other = Fixture::new();
    other.file("Secret.txt", "");
    std::os::unix::fs::symlink(&other.0, f.0.join("Linked")).unwrap();
    let mut index = Index::open(std::path::Path::new(":memory:")).unwrap();
    index.rebuild(&f.0).unwrap();
    assert!(index.search("Secret", "File").unwrap().is_empty());
}
