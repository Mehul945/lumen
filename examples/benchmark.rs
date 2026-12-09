use lumen::engine::Index;
use std::{path::PathBuf, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let count = std::env::args()
        .nth(1)
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(10_000);
    let base: PathBuf =
        std::env::temp_dir().join(format!("lumen-benchmark-{}", std::process::id()));
    let files = base.join("files");
    std::fs::create_dir_all(&files)?;
    for i in 0..count {
        let folder = files.join(format!("Project {:03}", i / 1000));
        std::fs::create_dir_all(&folder)?;
        std::fs::write(
            folder.join(format!("Quarterly budget report {i:06}.txt")),
            "Benchmark fixture\n",
        )?;
    }
    let mut index = Index::open(&base.join("index.db"))?;
    let (n, skipped, ms) = index.rebuild(&files).map_err(std::io::Error::other)?;
    println!("Dataset: {count} files; {n} indexed entries including folders/apps; {skipped} skipped; initial indexing {ms} ms");
    for q in [
        "budget",
        "report 000042",
        "qbr",
        "x",
        "Project",
        "no-such-document",
    ] {
        let mut timings = Vec::new();
        let mut matches = 0;
        for _ in 0..50 {
            let start = Instant::now();
            let hits = index.search(q, "All")?;
            timings.push(start.elapsed().as_secs_f64() * 1000.0);
            matches = hits.len();
        }
        timings.sort_by(f64::total_cmp);
        println!(
            "{q:?}: median {:.3} ms; p95 {:.3} ms; {matches} results",
            timings[25], timings[47]
        );
    }
    println!(
        "Index size: {} bytes",
        std::fs::metadata(base.join("index.db"))?.len()
            + std::fs::metadata(base.join("index.db-wal"))
                .map(|m| m.len())
                .unwrap_or(0)
    );
    drop(index);
    std::fs::remove_dir_all(base)?;
    Ok(())
}
