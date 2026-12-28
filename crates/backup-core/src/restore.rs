use std::{fs, io::Write, path::Component};

use camino::{Utf8Path, Utf8PathBuf};

use crate::error::{BackupError, Result};

pub fn sanitize_restore_target(base_path: &Utf8Path, requested: &Utf8Path) -> Result<Utf8PathBuf> {
    let joined = if requested.is_absolute() {
        requested.to_path_buf()
    } else {
        base_path.join(requested)
    };

    let mut normalized = Utf8PathBuf::new();
    for component in joined.components() {
        match component {
            camino::Utf8Component::RootDir | camino::Utf8Component::Prefix(_) => {
                normalized.push(component.as_str())
            }
            camino::Utf8Component::CurDir => {}
            camino::Utf8Component::ParentDir => {
                normalized.pop();
            }
            camino::Utf8Component::Normal(part) => normalized.push(part),
        }
    }

    if !normalized.starts_with(base_path) {
        return Err(BackupError::InvalidRestorePath);
    }

    Ok(normalized)
}

/// Writes one restored file below an explicit destination root.
///
/// Existing files are never replaced. Parent directories are checked with
/// `symlink_metadata` and rejects a symlink encountered during traversal. The
/// destination file is created with `create_new`, which makes concurrent file
/// creation fail safely instead of clobbering data.
pub fn write_restored_file(
    base_path: &Utf8Path,
    relative_path: &Utf8Path,
    contents: &[u8],
) -> Result<Utf8PathBuf> {
    let relative = std::path::Path::new(relative_path.as_str());
    if relative.as_os_str().is_empty()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(BackupError::InvalidRestorePath);
    }

    let requested_root = std::path::Path::new(base_path.as_str());
    fs::create_dir_all(requested_root)?;
    let root_metadata = fs::symlink_metadata(requested_root)?;
    if !root_metadata.file_type().is_dir() {
        return Err(BackupError::InvalidRestorePath);
    }
    let canonical_root = fs::canonicalize(requested_root)?;

    let mut parent = canonical_root.clone();
    let mut components = relative.components().peekable();
    while let Some(component) = components.next() {
        let Component::Normal(name) = component else {
            return Err(BackupError::InvalidRestorePath);
        };
        let candidate = parent.join(name);
        if components.peek().is_some() {
            match fs::symlink_metadata(&candidate) {
                Ok(metadata) if metadata.file_type().is_dir() => {}
                Ok(_) => return Err(BackupError::InvalidRestorePath),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    match fs::create_dir(&candidate) {
                        Ok(()) => {}
                        Err(create_error)
                            if create_error.kind() == std::io::ErrorKind::AlreadyExists => {}
                        Err(create_error) => return Err(create_error.into()),
                    }
                    if !fs::symlink_metadata(&candidate)?.file_type().is_dir() {
                        return Err(BackupError::InvalidRestorePath);
                    }
                }
                Err(error) => return Err(error.into()),
            }
            parent = candidate;
        } else {
            let mut output = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&candidate)?;
            let write_result = output.write_all(contents).and_then(|()| output.sync_all());
            if let Err(error) = write_result {
                drop(output);
                let _ = fs::remove_file(&candidate);
                return Err(error.into());
            }
            return Utf8PathBuf::from_path_buf(candidate)
                .map_err(|_| BackupError::InvalidRestorePath);
        }
    }

    Err(BackupError::InvalidRestorePath)
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use super::{sanitize_restore_target, write_restored_file};
    use camino::Utf8Path;

    #[test]
    fn rejects_path_traversal() {
        let base = Utf8Path::new("C:/restore");
        let traversal = Utf8Path::new("../windows/system32");
        assert!(sanitize_restore_target(base, traversal).is_err());
    }

    #[test]
    fn writes_nested_file_without_overwriting_existing_data() {
        let root =
            std::env::temp_dir().join(format!("backup-restore-safe-{}", uuid::Uuid::now_v7()));
        let root = Utf8Path::from_path(&root).unwrap();
        let output =
            write_restored_file(root, Utf8Path::new("DCIM/Camera/photo.bin"), b"photo bytes")
                .unwrap();
        assert_eq!(fs::read(output.as_str()).unwrap(), b"photo bytes");
        assert!(
            write_restored_file(root, Utf8Path::new("DCIM/Camera/photo.bin"), b"replacement")
                .is_err()
        );
        assert_eq!(fs::read(output.as_str()).unwrap(), b"photo bytes");
        fs::remove_dir_all(Path::new(root.as_str())).unwrap();
    }

    #[test]
    fn rejects_absolute_and_parent_paths_without_writing() {
        let root =
            std::env::temp_dir().join(format!("backup-restore-path-{}", uuid::Uuid::now_v7()));
        let root = Utf8Path::from_path(&root).unwrap();
        assert!(write_restored_file(root, Utf8Path::new("../outside.bin"), b"x").is_err());
        assert!(write_restored_file(root, Utf8Path::new("C:/outside.bin"), b"x").is_err());
        assert!(!Path::new(root.as_str()).exists());
    }

    #[test]
    fn rejects_a_file_in_the_parent_directory_chain() {
        let root = std::env::temp_dir().join(format!(
            "backup-restore-parent-file-{}",
            uuid::Uuid::now_v7()
        ));
        let root = Utf8Path::from_path(&root).unwrap();
        fs::create_dir_all(Path::new(root.as_str())).unwrap();
        fs::write(Path::new(root.as_str()).join("DCIM"), b"not a directory").unwrap();
        assert!(write_restored_file(root, Utf8Path::new("DCIM/photo.bin"), b"x").is_err());
        assert_eq!(
            fs::read(Path::new(root.as_str()).join("DCIM")).unwrap(),
            b"not a directory"
        );
        fs::remove_dir_all(Path::new(root.as_str())).unwrap();
    }
}
