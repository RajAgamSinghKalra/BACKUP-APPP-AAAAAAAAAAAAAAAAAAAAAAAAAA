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

#[cfg(test)]
mod tests {
    use super::sanitize_restore_target;
    use camino::Utf8Path;

    #[test]
    fn rejects_path_traversal() {
        let base = Utf8Path::new("C:/restore");
        let traversal = Utf8Path::new("../windows/system32");
        assert!(sanitize_restore_target(base, traversal).is_err());
    }
}
