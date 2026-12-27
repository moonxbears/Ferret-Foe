//! Canonical atomic file writer for `user://` saves, settings, story, and input configs.
//!
//! Writes to a sibling `.tmp` file in the same directory, flushes and fsyncs to disk, and
//! atomically renames over the destination path so crashes or disk-full errors never leave a
//! truncated or half-written `.cfg` file (and leaves zero stray backup files behind).

use godot::classes::{FileAccess, ProjectSettings};
use godot::obj::Singleton as _;
use godot::prelude::GString;
use std::fs::{self, File};
use std::io::Write as _;
use std::path::{Path, PathBuf};

/// Computes the sibling temporary path (`<file>.tmp`) in the same directory as `dest`.
pub fn sibling_temp_path(dest: &Path) -> PathBuf {
    let mut os = dest.as_os_str().to_os_string();
    os.push(".tmp");
    PathBuf::from(os)
}

/// Atomically writes `content` to `dest_path` using write -> flush -> `sync_all` -> `rename`.
///
/// Pure Rust (Godot-free) so `cargo test` exercises crash-safe replacement and error cleanup.
pub fn write_file_atomically(dest_path: &Path, content: &str) -> Result<(), String> {
    if dest_path.as_os_str().is_empty() {
        return Err("atomic write destination path is empty".to_string());
    }
    if let Some(parent) = dest_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|err| {
            format!(
                "failed to create parent directory '{}': {err}",
                parent.display()
            )
        })?;
    }

    let tmp_path = sibling_temp_path(dest_path);
    let write_res = (|| -> Result<(), String> {
        let mut file = File::create(&tmp_path).map_err(|err| {
            format!(
                "failed to create temp file '{}': {err}",
                tmp_path.display()
            )
        })?;
        file.write_all(content.as_bytes()).map_err(|err| {
            format!(
                "failed to write temp file '{}': {err}",
                tmp_path.display()
            )
        })?;
        file.flush().map_err(|err| {
            format!(
                "failed to flush temp file '{}': {err}",
                tmp_path.display()
            )
        })?;
        file.sync_all().map_err(|err| {
            format!(
                "failed to sync temp file '{}': {err}",
                tmp_path.display()
            )
        })?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = fs::rename(&tmp_path, dest_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "failed to rename '{}' -> '{}': {err}",
            tmp_path.display(),
            dest_path.display()
        ));
    }
    Ok(())
}

/// Atomically writes `content` to a Godot `user://` path by resolving it via `ProjectSettings`.
pub fn write_user_file_atomically(user_path: &str, content: &str) -> Result<(), String> {
    let gpath = GString::from(user_path);
    let global_path = ProjectSettings::singleton()
        .globalize_path(&gpath)
        .to_string();
    write_file_atomically(Path::new(&global_path), content)
        .map_err(|err| format!("{user_path}: {err}"))
}

/// Removes a `user://` file if it exists (and cleans up any stale sibling `.tmp`).
/// Returns `Ok(true)` if the primary file was removed.
pub fn remove_user_file_if_exists(user_path: &str) -> Result<bool, String> {
    let gpath = GString::from(user_path);
    let global_path = ProjectSettings::singleton()
        .globalize_path(&gpath)
        .to_string();
    let dest = Path::new(&global_path);
    let tmp = sibling_temp_path(dest);
    if tmp.exists() {
        let _ = fs::remove_file(&tmp);
    }
    if !FileAccess::file_exists(&gpath) && !dest.exists() {
        return Ok(false);
    }
    fs::remove_file(dest)
        .map(|()| true)
        .map_err(|err| format!("failed to delete {user_path} ({global_path}): {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_test_dir(tag: &str) -> PathBuf {
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "frizzy_foe_atomic_io_{tag}_{}_{}",
            std::process::id(),
            seq
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn atomic_write_creates_and_replaces_without_leaving_temp_file() {
        let dir = temp_test_dir("replace");
        let dest = dir.join("save_slot_1.cfg");
        let tmp = sibling_temp_path(&dest);

        write_file_atomically(&dest, "[meta]\nversion = 1\n").expect("first write");
        assert_eq!(fs::read_to_string(&dest).expect("read v1"), "[meta]\nversion = 1\n");
        assert!(!tmp.exists(), "temp file must not remain after write");

        write_file_atomically(&dest, "[meta]\nversion = 2\n").expect("second write");
        assert_eq!(fs::read_to_string(&dest).expect("read v2"), "[meta]\nversion = 2\n");
        assert!(!tmp.exists(), "temp file must not remain after overwrite");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_write_failure_cleans_up_temp_file_and_returns_error() {
        let dir = temp_test_dir("fail");
        // Attempting to rename a regular file over an existing directory must fail cleanly.
        let dest_dir = dir.join("occupied_dir");
        fs::create_dir_all(&dest_dir).expect("create blocking dir");
        let tmp = sibling_temp_path(&dest_dir);

        let err = write_file_atomically(&dest_dir, "payload").expect_err("must fail on directory");
        assert!(err.contains("rename"), "unexpected error: {err}");
        assert!(!tmp.exists(), "temp file must be removed after failed rename");

        let _ = fs::remove_dir_all(&dir);
    }
}
