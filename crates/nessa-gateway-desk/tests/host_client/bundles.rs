use super::*;

const ELF_X86: &[u8] = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0\x02\0\x3e\0";
const ELF_ARM: &[u8] = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0\x02\0\xb7\0";

fn linux(machine: &str) -> Platform {
    Platform {
        system: "Linux".into(),
        machine: machine.into(),
        libc: "glibc 2.35".into(),
    }
}

fn bundle(dir: &Path, files: &[(&str, &[u8])]) -> PathBuf {
    let mut builder = tar::Builder::new(Vec::new());
    for (name, body) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(body.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        builder.append_data(&mut header, name, *body).unwrap();
    }
    let tar = builder.into_inner().unwrap();
    let archive = dir.join("bundle.tar.zst");
    let compressed = ruzstd::encoding::compress_to_vec(
        tar.as_slice(),
        ruzstd::encoding::CompressionLevel::Fastest,
    );
    std::fs::write(&archive, compressed).unwrap();
    archive
}

#[test]
fn a_named_bundle_is_read_for_its_version_and_its_own_nessa() {
    let dir = tempfile::tempdir().unwrap();
    let archive = bundle(
        dir.path(),
        &[
            ("./version.txt", b"0.3.1\n"),
            ("./nessa", ELF_ARM),
            ("./node", b"x"),
        ],
    );
    let file = FileBundle {
        archive: archive.clone(),
        work: dir.path().join("work"),
    };
    let target = file.target(&linux("x86_64")).unwrap();
    assert_eq!(target.bundle, "linux-aarch64");
    assert_eq!(target.version, "0.3.1");
    assert_eq!(target.sha256, sha256_file(&archive).unwrap());
    let local = file.fetch(&target).unwrap();
    assert_eq!(std::fs::read(&local.program).unwrap(), ELF_ARM);

    let changed = Target {
        sha256: "0".repeat(64),
        ..target
    };
    assert!(file.fetch(&changed).unwrap_err().contains("changed"));
}

#[test]
fn a_bundle_without_version_or_nessa_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let archive = bundle(
        dir.path(),
        &[("./sub/version.txt", b"1"), ("./sub/nessa", b"x")],
    );
    let file = FileBundle {
        archive,
        work: dir.path().join("work"),
    };
    assert!(file.target(&linux("x86_64")).is_err());
    let target = Target {
        bundle: "linux-x86_64".into(),
        version: "1".into(),
        sha256: sha256_file(&dir.path().join("bundle.tar.zst")).unwrap(),
        glibc: None,
    };
    assert!(file.fetch(&target).unwrap_err().contains("no nessa"));
}

#[test]
fn a_named_bundle_says_which_machine_its_nessa_is_built_for() {
    let dir = tempfile::tempdir().unwrap();
    for (program, expected) in [
        (ELF_X86, Ok("linux-x86_64")),
        (ELF_ARM, Ok("linux-aarch64")),
        (&b"#!/bin/sh\n"[..], Err("not a little-endian ELF")),
    ] {
        let archive = bundle(dir.path(), &[("./version.txt", b"1"), ("./nessa", program)]);
        let file = FileBundle {
            archive,
            work: dir.path().join("work"),
        };
        match (file.target(&linux("aarch64")), expected) {
            (Ok(target), Ok(bundle)) => assert_eq!(target.bundle, bundle),
            (Err(why), Err(part)) => assert!(why.contains(part), "{why}"),
            (got, want) => panic!("{:?} vs {want:?}", got.map(|t| t.bundle)),
        }
    }
}

fn shipped(work: &Path) -> (tempfile::TempDir, ShippedBundles) {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/host_client/shipped");
    let copy = tempfile::tempdir().unwrap();
    for entry in std::fs::read_dir(&fixtures).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), copy.path().join(entry.file_name())).unwrap();
    }
    let public_key = std::fs::read_to_string(fixtures.join("public-key.txt")).unwrap();
    let bundles = ShippedBundles {
        directory: copy.path().to_path_buf(),
        work: work.to_path_buf(),
        version: "0.9.0".into(),
        public_key,
    };
    (copy, bundles)
}

#[test]
fn shipped_bundles_give_each_machine_its_own_signed_bundle() {
    let work = tempfile::tempdir().unwrap();
    let (_copy, bundles) = shipped(work.path());
    for (machine, bundle, code) in [
        ("x86_64", "linux-x86_64", 0x3e_u8),
        ("aarch64", "linux-aarch64", 0xb7),
    ] {
        let target = bundles.target(&linux(machine)).unwrap();
        assert_eq!(target.bundle, bundle);
        assert_eq!(target.version, "0.9.0");
        assert_eq!(target.glibc.as_deref(), Some("2.28"));
        let local = bundles.fetch(&target).unwrap();
        assert_eq!(std::fs::read(&local.program).unwrap()[18], code);
        assert_eq!(sha256_file(&local.archive).unwrap(), target.sha256);
    }
    assert!(bundles.target(&linux("riscv64")).is_err());
}

#[test]
fn shipped_bundles_are_refused_unless_signed_for_this_build_and_unchanged() {
    let work = tempfile::tempdir().unwrap();
    let (_copy, mut bundles) = shipped(work.path());
    bundles.version = "0.9.1".into();
    assert!(bundles.target(&linux("x86_64")).is_err());

    let (_copy, mut bundles) = shipped(work.path());
    bundles.public_key = ELF_X86.iter().map(|_| 'A').collect();
    assert!(bundles.target(&linux("x86_64")).is_err());

    let (copy, bundles) = shipped(work.path());
    let target = bundles.target(&linux("x86_64")).unwrap();
    let archive = copy.path().join("nessa-host-0.9.0-linux-x86_64.tar.zst");
    let mut bytes = std::fs::read(&archive).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    std::fs::write(&archive, bytes).unwrap();
    let refused = bundles.fetch(&target).unwrap_err();
    assert!(refused.contains("does not match"), "{refused}");

    let (copy, bundles) = shipped(work.path());
    let target = bundles.target(&linux("x86_64")).unwrap();
    let manifest = copy.path().join("host-manifest.json");
    let text = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(&manifest, text.replace("2.28", "2.17")).unwrap();
    assert!(bundles.fetch(&target).is_err());
}

#[test]
fn shipped_bundles_are_found_only_beside_a_program_with_a_manifest() {
    let dir = tempfile::tempdir().unwrap();
    let runtime = dir.path().join("Resources/runtime");
    std::fs::create_dir_all(&runtime).unwrap();
    std::fs::write(runtime.join("nessa"), b"x").unwrap();
    let work = dir.path().join("work");
    assert!(ShippedBundles::beside(&runtime.join("nessa"), work.clone()).is_none());
    let shipped = dir.path().join("Resources/host-bundles");
    std::fs::create_dir_all(&shipped).unwrap();
    std::fs::write(shipped.join("host-manifest.json"), b"{}").unwrap();
    let found = ShippedBundles::beside(&runtime.join("nessa"), work).unwrap();
    assert_eq!(found.directory, std::fs::canonicalize(&shipped).unwrap());
    let refused = found.target(&linux("x86_64")).unwrap_err();
    assert!(refused.contains("shipped with this app"), "{refused}");
}
