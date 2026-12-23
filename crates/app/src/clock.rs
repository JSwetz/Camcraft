//! The monotonic-clock seam (#31, M13.3): code that times itself reads
//! `camcraft_app::clock::Instant`, never `std::time::Instant` directly.
//! Native builds get std's own type (the alias costs nothing). On
//! wasm32-unknown-unknown std's `Instant::now()` panics - there is no
//! clock syscall - so there the alias is `web_time::Instant`, which reads
//! the browser's `performance.now()` behind the same API.
//! Provenance: our own seam; the web-time crate's documented drop-in API.

#[cfg(not(target_arch = "wasm32"))]
pub use std::time::Instant;
#[cfg(target_arch = "wasm32")]
pub use web_time::Instant;

/// The time since this process first read it, on the seam's clock: the
/// host clock that camcraft-sim's playback worker times itself with
/// (#2268, `camcraft_sim::play::Clock`).
#[must_use]
pub fn monotonic() -> std::time::Duration {
    static ORIGIN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    ORIGIN.get_or_init(Instant::now).elapsed()
}

#[cfg(test)]
mod tests {
    use super::Instant;
    use std::time::Duration;

    #[test]
    fn clock_seam_is_monotonic_and_does_duration_math() {
        let a = Instant::now();
        let b = Instant::now();
        assert!(b >= a);
        let later = a + Duration::from_millis(5);
        assert_eq!(later.duration_since(a), Duration::from_millis(5));
        assert!(crate::logging::elapsed_ms(a) < 60_000);
    }

    /// Sources that read std's `Instant` and never run in a browser: each is
    /// compiled for native targets only, or stops before its clock.
    const NATIVE_ONLY: [&str; 6] = [
        "app/src/clock.rs",                        // the seam
        "app/src/commands/import_dwg.rs",          // times a dwg2dxf process
        "app/src/geometry/import/cadmpeg/run.rs",  // cfg(not wasm32) at `mod cadmpeg`
        "app/src/mcp/external_child.rs",           // cfg(not wasm32) at its `mod`
        "app/src/mcp/external_client.rs",          // cfg(not wasm32) at its `mod`
        "ui/src/egui_app/shell_window",            // cfg(not wasm32) at `mod shell_window`
    ];

    /// True when `source` names std's `Instant` outside a comment.
    fn names_std_instant(source: &str) -> bool {
        let code: String = source
            .lines()
            .map(|l| l.split("//").next().unwrap_or_default())
            .flat_map(|l| l.chars().filter(|c| !c.is_whitespace()))
            .collect();
        code.contains("std::time::Instant")
            || code.split("std::time::{").skip(1).any(|r| r.split('}').next().is_some_and(|u| u.split(',').any(|n| n == "Instant" || n.starts_with("Instantas"))))
    }

    fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("source folder").map(|e| e.expect("entry").path()) {
            if entry.is_dir() {
                sources(&entry, out);
            } else if entry.extension().is_some_and(|x| x == "rs") {
                out.push(entry);
            }
        }
    }

    /// #8386: the live approval window read std's clock in each frame, and
    /// the browser app stopped on its first frame.
    #[test]
    fn code_that_the_browser_runs_reads_the_clock_seam() {
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("crates folder");
        let mut files = Vec::new();
        for src in ["app/src", "ui/src"] {
            sources(&crates.join(src), &mut files);
        }
        assert!(files.len() > 500, "the scan found only {} files", files.len());
        let bad: Vec<String> = files
            .iter()
            .map(|f| (f, f.strip_prefix(crates).expect("under crates").to_string_lossy().replace('\\', "/")))
            .filter(|(_, name)| !name.contains("test") && !NATIVE_ONLY.iter().any(|n| name.starts_with(n)))
            .filter(|(f, _)| names_std_instant(&std::fs::read_to_string(f).expect("source")))
            .map(|(_, name)| name)
            .collect();
        assert!(bad.is_empty(), "std's Instant panics in the browser; use camcraft_app::clock::Instant in: {bad:?}");
        assert!(names_std_instant("use std::time::{Duration, Instant};") && names_std_instant("let t = std::time::Instant::now();"));
        assert!(!names_std_instant("// std::time::Instant\nuse std::time::Duration;"));
    }
}
