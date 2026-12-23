use nessa_gateway::product::GatewayName;
use nessa_local_storage::PrivateTempFile;
use std::{fs, io, io::Write, path::Path};

const FILE: &str = "follow-name.txt";

pub(super) fn keep(namespace: &Path) -> GatewayName {
    let made = GatewayName::new(uuid::Uuid::new_v4().simple().to_string())
        .expect("a random name has letters and digits");
    match kept(namespace, &made) {
        Ok(name) => name,
        Err(error) => {
            tracing::warn!(
                target: "nessa::following",
                %error,
                "places won't count after a restart, because this gateway's name could not be kept"
            );
            made
        }
    }
}

fn kept(namespace: &Path, made: &GatewayName) -> io::Result<GatewayName> {
    let file = namespace.join(FILE);
    match fs::read_to_string(&file) {
        Ok(text) => {
            if let Some(name) = GatewayName::new(text) {
                return Ok(name);
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) if error.kind() == io::ErrorKind::InvalidData => {}
        Err(error) => return Err(error),
    }
    let mut partial = PrivateTempFile::new_in(namespace)?;
    partial.as_file_mut().write_all(made.as_str().as_bytes())?;
    partial.as_file().sync_all()?;
    partial.persist(&file)?;
    Ok(made.clone())
}

pub(super) fn forget(namespace: &Path) -> io::Result<()> {
    match fs::remove_file(namespace.join(FILE)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn namespace() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        nessa_local_storage::create_directory(&root.path().join("gateway")).unwrap();
        root
    }

    #[test]
    fn spec_follow_027_a_name_stays_through_a_restart_until_it_is_forgotten() {
        let root = namespace();
        let gateway = root.path().join("gateway");
        let first = keep(&gateway);
        assert_eq!(keep(&gateway), first);
        forget(&gateway).unwrap();
        forget(&gateway).unwrap();
        let second = keep(&gateway);
        assert_ne!(second, first);
        assert_eq!(keep(&gateway), second);
    }

    #[test]
    fn spec_follow_027_a_name_that_can_not_be_used_is_replaced() {
        for broken in [&b""[..], b"a.b", b"\xff\xfe"] {
            let root = namespace();
            let gateway = root.path().join("gateway");
            fs::write(gateway.join(FILE), broken).unwrap();
            let name = keep(&gateway);
            assert_eq!(keep(&gateway), name);
        }
    }

    #[test]
    fn spec_follow_027_a_name_that_can_not_be_kept_is_a_new_one_each_time() {
        let root = namespace();
        let gateway = root.path().join("gateway");
        fs::create_dir(gateway.join(FILE)).unwrap();
        assert_ne!(keep(&gateway), keep(&gateway));
        assert!(forget(&gateway).is_err());
    }
}
