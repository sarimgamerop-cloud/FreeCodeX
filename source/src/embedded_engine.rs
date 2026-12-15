//! Python engine sources bundled into the executable.
//!
//! The desktop app can be copied and run as a single .exe without a separate
//! checkout of the Python engine. On first use the sources are extracted into
//! the app data directory and Python is pointed at that extracted package.

use std::fs;
use std::path::PathBuf;

use crate::config::app_data_dir;

const ENGINE_FILES: &[(&str, &str)] = &[
    ("__init__.py", include_str!("../../src/fcc_filler/__init__.py")),
    ("__main__.py", include_str!("../../src/fcc_filler/__main__.py")),
    ("ai.py", include_str!("../../src/fcc_filler/ai.py")),
    ("cli.py", include_str!("../../src/fcc_filler/cli.py")),
    ("course.py", include_str!("../../src/fcc_filler/course.py")),
    ("dashboard.py", include_str!("../../src/fcc_filler/dashboard.py")),
    ("harness.py", include_str!("../../src/fcc_filler/harness.py")),
    ("mcp_server.py", include_str!("../../src/fcc_filler/mcp_server.py")),
    ("runner.py", include_str!("../../src/fcc_filler/runner.py")),
    ("status.py", include_str!("../../src/fcc_filler/status.py")),
    ("web.py", include_str!("../../src/fcc_filler/web.py")),
    ("web/dashboard.html", include_str!("../../src/fcc_filler/web/dashboard.html")),
];

/// Extract the bundled engine into `%LOCALAPPDATA%/fcc-filler-app/engine-src`
/// and return that directory, or `None` if it could not be written.
pub fn extract() -> Option<PathBuf> {
    let root = app_data_dir().join("engine-src");
    for (relative, contents) in ENGINE_FILES {
        let path = root.join("fcc_filler").join(relative);
        if let Some(parent) = path.parent() {
            if fs::create_dir_all(parent).is_err() {
                return None;
            }
        }
        let unchanged = fs::read_to_string(&path)
            .map(|existing| existing == *contents)
            .unwrap_or(false);
        if !unchanged && fs::write(&path, contents).is_err() {
            return None;
        }
    }
    Some(root)
}
