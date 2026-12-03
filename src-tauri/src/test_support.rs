//! The helpers that the tests of the crate share.
//!
//! Every test that needs a directory of its own takes one from
//! [`TempDir`]. The directory is named after the process and a counter, so
//! two checkouts that run the same test at the same time never share one,
//! and it is removed again when the test is over.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Counts the directories that were handed out, so that two tests of one run
/// never end up in the same directory.
static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A directory that exists for as long as the value lives.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    /// Creates a fresh, empty directory named after the test.
    pub fn new(test_name: &str) -> TempDir {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "minimax_usage_widget_{}_{}_{test_name}",
            std::process::id(),
            unique
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("failed to create the temp dir");
        TempDir { path }
    }

    /// The path of the directory.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// A path inside the directory.
    pub fn join(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}
