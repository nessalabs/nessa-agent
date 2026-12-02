---
id: tooling-host-bundle
title: Headless host bundle
kind: operation
status: implemented
sourceRevision: "4c5da812c267b5ac0d633a9c322022126412b72b"
summary: "A release builds the Linux runtime in a glibc 2.28 container, packs it
  as one archive, describes it from its own bytes in a signed manifest, and
  checks that manifest the way `nessa host add` will before uploading it."
parent: tooling
sources:
  - .github/workflows/host-bundle.yml
  - .github/workflows/release.yml
  - scripts/desktop/host-bundle.mjs
  - scripts/desktop/host-runtime-container.sh
  - scripts/desktop/elf-requirements.mjs
  - scripts/desktop/minisign.mjs
  - scripts/desktop/release-assets.mjs
diagramLinks: {}
model:
  spec: tla/services/tooling/HostBundle.tla
  config: tla/services/tooling/HostBundle.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T21:42:48.322Z
  config: tla/services/tooling/HostBundle.cfg
  modelDigest: 7f6fad781da6647fe6c9aa767370ef2e12bcf005103104b664b776dd6fe2e467
  states: 65
  held:
    - TypeOK
    - PublishedDescribesItsBytes
    - AcceptedOnlyWhatWasPublished
  broke: []
  unchecked: []
---
# Headless host bundle

A host is a Linux machine that runs `nessa server` with no desktop app, set
up from a laptop by `nessa host add <ssh-name>` (plan D5, R9, R10). Every
release publishes what that command uploads:

| File | What it is |
|---|---|
| `nessa-host-<version>-linux-x86_64.tar.zst` | The prepared Linux runtime: `nessa`, `nessa-mcp`, Node, the agent adapters, `models.json`, `web/` (the browser app) and the runtime's `manifest.json` with its fingerprint. |
| `host-manifest.json` | `{"schema": 1, "version", "bundles": {"linux-x86_64": {"file", "sha256", "size", "glibc", "libraries"}}}` |
| `host-manifest.json.sig` | Tauri's minisign signature of the manifest, made with the updater key. |

The archive's root is the runtime directory itself (`./nessa`, `./node`,
`./web/...`): no top-level folder. Members are sorted, owned by `0:0`, carry
the commit's time and no access times, so one tree packs to the same bytes.
`nessa service stage` unpacks it after checking only its sha256 (R9); the
signature is the client's check.

## One release

```mermaid
stateDiagram-v2
    [*] --> Preparing: tag pushed, updater key pairing passed
    Preparing --> Packed: prepare-linux in the glibc 2.28 container / runtime fingerprinted
    Preparing --> Refused: an ELF file needs a newer glibc or a library the host would install
    Packed --> Described: unpack the archive again / sha256, size, glibc from its own bytes
    Described --> Signed: tauri signer sign host-manifest.json
    Signed --> Checked: signature against the app's key, version, every archive's size and sha256
    Signed --> Refused: any check fails
    Checked --> Published: release job checks the downloaded set again, then uploads the draft
    Refused --> [*]
    Published --> [*]
```

## What a host can run

The floor a manifest publishes is read from every ELF file inside the
archive being published, not from the container it was built in: npm can
bring a prebuilt binary that asks for more than the linker had.
`elf-requirements.mjs` reads the two things the dynamic loader reads, the
`DT_NEEDED` libraries and the `SHT_GNU_verneed` symbol versions. Packing and
describing both refuse when:

- a file is for another machine than the target's;
- a file loads a library other than glibc's own and the compiler runtimes
  `libgcc_s`, `libstdc++` and `libatomic` (a host bundle must not need
  `libssl`, `libdbus` or `libsqlite` installed);
- a file needs a `GLIBC_` version newer than 2.28, or a C++ runtime newer than
  GCC 8 ships (`GLIBCXX_3.4.25`, `CXXABI_1.3.11`);
- the tree no longer matches its runtime fingerprint, or was prepared for
  another target.

The compiler runtimes the bundle does load are listed in the manifest's
`libraries` (the bundled Node needs `libatomic.so.1`, which minimal images
can lack), so a client can probe the host for them before uploading.

The container is AlmaLinux 8 (glibc 2.28), pinned by digest, with the same
`prepare-linux.mjs` the desktop build uses and terminals built in.
glibc before 2.34 keeps `shm_open` in `librt`, and pty-runtime's Ghostty
bootstrap links its check programs without `-lrt`, so the container's `cc`
adds `-lrt` to link steps (compile-only steps are left alone).

## Checking it the way a client will

`host-bundle.mjs verify` is the client's check, run before anything is
uploaded: the signature with the public key in `src-tauri/tauri.conf.json`
(the one the installed app trusts), including the signed trusted comment;
then `schema`, `version`, every target present under its published name and
no others, and each archive's size and sha256. A pull request that changes
how the bundle is built runs the whole job, signing with a key made for that
run so the release key never reaches pull-request code.

## Rules the model checks

[`HostBundle.tla`](../../tla/services/tooling/HostBundle.tla) lets the
archive be rebuilt, the manifest rewritten and the manifest re-signed in any
order before publishing.

| Rule | Meaning |
|---|---|
| `PublishedDescribesItsBytes` | What is published is an archive, a manifest computed from that archive, and a signature over that manifest. |
| `AcceptedOnlyWhatWasPublished` | A client accepts only a published set. |

| Control | Breaks |
|---|---|
| Verify checks the signature but not the archive's sha256 | `PublishedDescribesItsBytes` |
| Rebuilding the archive keeps an earlier check | `PublishedDescribesItsBytes` |
| Publish without checking | `PublishedDescribesItsBytes` |

The controls are in
[`scripts/state-docs/probes/host-bundle.mjs`](../../../../scripts/state-docs/probes/host-bundle.mjs).
The ELF reader, the minisign check and every refusal above are unit-tested
with negative controls in `scripts/desktop/*.test.mjs`.

## Model coverage

Direct model: one release's archive, manifest, signature, check and
publication, with rebuilds at any point.

Excluded: the container build itself (checked by running it in CI), the
upload, aarch64 (not built yet), and the host-side unpack, which the host
install model owns (`nessa service stage`, [#1663](https://github.com/nessalabs/nessa-agent/pull/1663)).
