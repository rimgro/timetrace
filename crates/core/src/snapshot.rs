//! Content-addressed snapshot store.
//!
//! Snapshots are written once per distinct image. Two frames that show the same
//! screen share one file, which keeps disk use close to the number of *changes*
//! rather than the number of observations.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::error::Result;

#[derive(Debug, Clone)]
pub struct SnapshotStore {
    root: PathBuf,
}

impl SnapshotStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Stores `bytes` and returns the path relative to the store root
    /// (`ab/cd/<hash>.<ext>`). Identical bytes are stored once. The extension
    /// follows the actual image format, so old PNG snapshots and new JPEG or
    /// WebP captures can live in the same store.
    pub fn put(&self, bytes: &[u8]) -> Result<String> {
        let ext = extension(bytes);
        let hash = blake3::hash(bytes).to_hex().to_string();
        let (a, b) = hash.split_at(2);
        let (b, _) = b.split_at(2);
        let dir = self.root.join(a).join(b);
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{hash}.{ext}"));
        if !path.exists() {
            let tmp = dir.join(format!(".{hash}.tmp"));
            std::fs::write(&tmp, bytes)?;
            std::fs::rename(&tmp, &path)?;
        }
        Ok(format!("{a}/{b}/{hash}.{ext}"))
    }

    pub fn get(&self, rel: &str) -> Result<Vec<u8>> {
        let safe = sanitize_rel(rel)?;
        Ok(std::fs::read(self.root.join(safe))?)
    }

    pub fn path(&self, rel: &str) -> Result<PathBuf> {
        Ok(self.root.join(sanitize_rel(rel)?))
    }

    pub fn total_bytes(&self) -> u64 {
        walk_size(&self.root)
    }

    /// Deletes files older than `cutoff`.
    pub fn purge_before(&self, cutoff: SystemTime) -> Result<usize> {
        let mut removed = 0;
        purge_dir(&self.root, cutoff, &mut removed)?;
        Ok(removed)
    }

    /// Deletes oldest files until the store fits in `max_bytes`.
    pub fn enforce_budget(&self, max_bytes: u64) -> Result<usize> {
        let mut files = Vec::new();
        collect_files(&self.root, &mut files)?;
        let mut total: u64 = files.iter().map(|(_, _, s)| *s).sum();
        if total <= max_bytes {
            return Ok(0);
        }
        files.sort_by_key(|(_, m, _)| *m);
        let mut removed = 0;
        for (path, _, size) in files {
            if total <= max_bytes {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                total = total.saturating_sub(size);
                removed += 1;
            }
        }
        Ok(removed)
    }
}

/// Image format from the file signature. Unknown bytes stay `.png` to preserve
/// the behaviour of older stores and test fixtures.
fn extension(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "jpg"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "webp"
    } else {
        "png"
    }
}

/// HTTP content type for a stored snapshot path.
pub fn content_type(rel: &str) -> &'static str {
    match Path::new(rel)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        _ => "image/png",
    }
}

fn sanitize_rel(rel: &str) -> Result<PathBuf> {
    let p = PathBuf::from(rel);
    if p.is_absolute()
        || p.components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(crate::error::CoreError::Invalid(format!(
            "unsafe snapshot path: {rel}"
        )));
    }
    Ok(p)
}

fn walk_size(dir: &Path) -> u64 {
    let mut files = Vec::new();
    let _ = collect_files(dir, &mut files);
    files.iter().map(|(_, _, s)| *s).sum()
}

fn collect_files(dir: &Path, out: &mut Vec<(PathBuf, SystemTime, u64)>) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let meta = entry.metadata()?;
        if meta.is_dir() {
            collect_files(&path, out)?;
        } else if meta.is_file() {
            out.push((
                path,
                meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                meta.len(),
            ));
        }
    }
    Ok(())
}

fn purge_dir(dir: &Path, cutoff: SystemTime, removed: &mut usize) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let meta = entry.metadata()?;
        if meta.is_dir() {
            purge_dir(&path, cutoff, removed)?;
        } else if meta.modified().map(|m| m < cutoff).unwrap_or(false) {
            std::fs::remove_file(&path)?;
            *removed += 1;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_bytes_are_stored_once() {
        let dir = tempfile::tempdir().unwrap();
        let store = SnapshotStore::new(dir.path());
        let a = store.put(b"png-one").unwrap();
        let b = store.put(b"png-one").unwrap();
        let c = store.put(b"png-two").unwrap();
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(store.get(&a).unwrap(), b"png-one");
        assert!(store.total_bytes() > 0);
    }

    #[test]
    fn extension_follows_the_image_signature() {
        let dir = tempfile::tempdir().unwrap();
        let store = SnapshotStore::new(dir.path());
        let jpeg = store.put(&[0xFF, 0xD8, 0xFF, 0x00]).unwrap();
        let webp = store.put(b"RIFF\x10\x00\x00\x00WEBPVP8 ").unwrap();
        let png = store.put(b"\x89PNG\r\n\x1a\n").unwrap();
        assert!(jpeg.ends_with(".jpg"));
        assert!(webp.ends_with(".webp"));
        assert!(png.ends_with(".png"));
        assert_eq!(content_type(&jpeg), "image/jpeg");
        assert_eq!(content_type(&webp), "image/webp");
        assert_eq!(content_type(&png), "image/png");
    }

    #[test]
    fn traversal_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let store = SnapshotStore::new(dir.path());
        assert!(store.get("../../etc/passwd").is_err());
    }
}
