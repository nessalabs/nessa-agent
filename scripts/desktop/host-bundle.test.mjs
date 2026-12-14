import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  renameSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import test from "node:test"

import { elfBytes } from "./elf-fixture.mjs"
import {
  checkManifestShape,
  inspectHostRuntime,
  memberStaysInRoot,
  pack,
  verifyHostRelease,
  writeHostManifest,
} from "./host-bundle.mjs"
import { minisignKeyPair, minisignSign } from "./minisign-fixture.mjs"
import { HOST_MANIFEST, hostBundleName } from "./release-assets.mjs"
import { runtimeFingerprint } from "./runtime-fingerprint.mjs"

const TARGET = "x86_64-unknown-linux-gnu"
const ARM = "aarch64-unknown-linux-gnu"
const GNU_TAR = {
  skip: process.platform !== "linux" && "host bundles are packed with GNU tar on Linux",
}
const VERSION = "0.3.0"
const GLIBC_228 = {
  needed: ["libc.so.6", "libgcc_s.so.1"],
  versions: { "libc.so.6": ["GLIBC_2.2.5", "GLIBC_2.17", "GLIBC_2.28"] },
}

function scratch(t, prefix) {
  const directory = mkdtempSync(join(tmpdir(), prefix))
  t.after(() => rmSync(directory, { recursive: true, force: true }))
  return directory
}

function write(root, name, contents, mode = 0o644) {
  const path = join(root, name)
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, contents, { mode })
}

const RUNTIME_EXECUTABLES = ["node", "nessa", "nessa-mcp", "nessa-terminal-helper"]

function seal(root, target = TARGET, executables = RUNTIME_EXECUTABLES) {
  rmSync(join(root, "manifest.json"), { force: true })
  writeFileSync(
    join(root, "manifest.json"),
    JSON.stringify({ target, executables, fingerprint: runtimeFingerprint(root) }),
  )
}

function runtime(
  t,
  { nessa, extra = {}, target, machine = "x86_64", helper = true, executables } = {},
) {
  const root = scratch(t, "nessa-host-runtime-")
  write(root, "nessa", elfBytes(nessa ?? { ...GLIBC_228, machine }), 0o755)
  write(root, "nessa-mcp", elfBytes({ ...GLIBC_228, machine }), 0o755)
  if (helper)
    write(root, "nessa-terminal-helper", elfBytes({ ...GLIBC_228, machine }), 0o755)
  write(
    root,
    "node",
    elfBytes({
      machine,
      needed: ["libc.so.6", "libstdc++.so.6"],
      versions: {
        "libc.so.6": ["GLIBC_2.17"],
        "libstdc++.so.6": ["GLIBCXX_3.4.21", "CXXABI_1.3.9"],
      },
    }),
    0o755,
  )
  write(root, "web/desktop.html", "<!doctype html>")
  write(root, "claude-acp/node_modules/.bin/agent", "#!/usr/bin/env node\n", 0o755)
  for (const [name, contents] of Object.entries(extra)) write(root, name, contents, 0o755)
  seal(root, target, executables)
  return root
}

async function release(t, runtimeRoot = runtime(t)) {
  const directory = scratch(t, "nessa-host-release-")
  for (const [target, root] of [
    [TARGET, runtimeRoot],
    [ARM, runtime(t, { machine: "aarch64", target: ARM })],
  ])
    await pack({
      runtime: root,
      target,
      version: VERSION,
      into: directory,
      mtime: "1700000000",
    })
  await writeHostManifest({ directory, version: VERSION })
  const key = minisignKeyPair()
  const manifestPath = join(directory, HOST_MANIFEST)
  writeFileSync(`${manifestPath}.sig`, minisignSign(key, readFileSync(manifestPath)))
  return {
    directory,
    key,
    manifestPath,
    archive: join(directory, hostBundleName(VERSION, TARGET)),
    armArchive: join(directory, hostBundleName(VERSION, ARM)),
  }
}

function sha256(path) {
  return createHash("sha256").update(readFileSync(path)).digest("hex")
}

test(
  "packs, describes, signs and verifies a release the way a client checks it",
  GNU_TAR,
  async (t) => {
    const { directory, key, archive, armArchive } = await release(t)
    const manifest = await verifyHostRelease({
      directory,
      version: VERSION,
      publicKeyText: key.publicKeyText,
    })
    assert.deepEqual(manifest, {
      schema: 1,
      version: VERSION,
      bundles: {
        "linux-x86_64": {
          file: `nessa-host-${VERSION}-linux-x86_64.tar.zst`,
          sha256: sha256(archive),
          size: readFileSync(archive).length,
          glibc: "2.28",
          libraries: ["libgcc_s.so.1", "libstdc++.so.6"],
        },
        "linux-aarch64": {
          file: `nessa-host-${VERSION}-linux-aarch64.tar.zst`,
          sha256: sha256(armArchive),
          size: readFileSync(armArchive).length,
          glibc: "2.28",
          libraries: ["libgcc_s.so.1", "libstdc++.so.6"],
        },
      },
    })
  },
)

test("the same runtime packs to the same bytes", GNU_TAR, async (t) => {
  const root = runtime(t)
  const first = await release(t, root)
  const second = await release(t, root)
  assert.equal(sha256(first.archive), sha256(second.archive))
})

test("the archive's root is the runtime itself", GNU_TAR, async (t) => {
  const { archive } = await release(t)
  const { spawnSync } = await import("node:child_process")
  const { zstdDecompressSync } = await import("node:zlib")
  const listing = spawnSync(
    "tar",
    ["--list", "--verbose", "--numeric-owner", "--file=-"],
    {
      input: zstdDecompressSync(readFileSync(archive)),
      encoding: "utf8",
    },
  ).stdout
  assert.match(listing, / 0\/0 .* \.\/nessa$/m)
  assert.match(listing, /^-rwxr-xr-x .* \.\/node$/m)
  assert.match(listing, / \.\/web\/desktop\.html$/m)
  assert.match(listing, / 0\/0 .* \.\/version\.txt$/m)
  assert.doesNotMatch(listing, /PaxHeaders.*atime/)
})

test(
  "refuses to publish a manifest that does not describe the archive beside it",
  GNU_TAR,
  async (t) => {
    const { directory, key, archive } = await release(t)
    const bytes = readFileSync(archive)
    bytes[bytes.length - 1] ^= 0xff
    writeFileSync(archive, bytes)
    await assert.rejects(
      verifyHostRelease({
        directory,
        version: VERSION,
        publicKeyText: key.publicKeyText,
      }),
      /has sha256 .* says/,
    )
    writeFileSync(archive, Buffer.concat([bytes, Buffer.from([0])]))
    await assert.rejects(
      verifyHostRelease({
        directory,
        version: VERSION,
        publicKeyText: key.publicKeyText,
      }),
      /bytes; host-manifest\.json says/,
    )
  },
)

test(
  "refuses a manifest the client's key did not sign as it stands",
  GNU_TAR,
  async (t) => {
    const { directory, key, manifestPath } = await release(t)
    const publicKeyText = key.publicKeyText
    const manifest = JSON.parse(readFileSync(manifestPath, "utf8"))
    manifest.bundles["linux-x86_64"].glibc = "2.17"
    writeFileSync(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`)
    await assert.rejects(
      verifyHostRelease({ directory, version: VERSION, publicKeyText }),
      /does not match/,
    )
    await assert.rejects(
      verifyHostRelease({
        directory,
        version: VERSION,
        publicKeyText: minisignKeyPair().publicKeyText,
      }),
      /client trusts key/,
    )
    rmSync(`${manifestPath}.sig`)
    await assert.rejects(
      verifyHostRelease({ directory, version: VERSION, publicKeyText }),
      /nothing signed/,
    )
  },
)

test("refuses a signed manifest for another version", GNU_TAR, async (t) => {
  const { directory, key } = await release(t)
  await assert.rejects(
    verifyHostRelease({ directory, version: "0.3.1", publicKeyText: key.publicKeyText }),
    /is for 0\.3\.0, not 0\.3\.1/,
  )
})

test("a manifest must name every target under its published name and nothing else", () => {
  const bundle = {
    file: hostBundleName(VERSION, TARGET),
    sha256: "a".repeat(64),
    size: 1,
    glibc: "2.28",
    libraries: ["libatomic.so.1"],
  }
  const targets = [TARGET]
  const valid = { schema: 1, version: VERSION, bundles: { "linux-x86_64": bundle } }
  checkManifestShape(valid, VERSION, targets)
  assert.throws(() => checkManifestShape(valid, VERSION), /no linux-aarch64 bundle/)
  const refusals = [
    [{ ...valid, schema: 2 }, /schema 2/],
    [{ ...valid, bundles: {} }, /no linux-x86_64 bundle/],
    [
      { ...valid, bundles: { ...valid.bundles, "linux-aarch64": bundle } },
      /unknown bundles: linux-aarch64/,
    ],
    [
      { ...valid, bundles: { "linux-x86_64": { ...bundle, file: "../nessa" } } },
      /names \.\.\/nessa/,
    ],
    [
      { ...valid, bundles: { "linux-x86_64": { ...bundle, sha256: "abc" } } },
      /no sha256/,
    ],
    [{ ...valid, bundles: { "linux-x86_64": { ...bundle, size: 0 } } }, /no size/],
    [
      { ...valid, bundles: { "linux-x86_64": { ...bundle, glibc: "2.31" } } },
      /above 2\.28/,
    ],
  ]
  refusals.push([
    { ...valid, bundles: { "linux-x86_64": { ...bundle, libraries: ["libssl.so.3"] } } },
    /outside the compiler runtimes/,
  ])
  for (const [manifest, refusal] of refusals)
    assert.throws(() => checkManifestShape(manifest, VERSION, targets), refusal)
})

test("refuses a runtime the promised hosts could not load", (t) => {
  const refusals = [
    [
      { nessa: { needed: ["libc.so.6"], versions: { "libc.so.6": ["GLIBC_2.34"] } } },
      /needs glibc 2\.34, newer than the 2\.28/,
    ],
    [
      {
        nessa: {
          needed: ["libc.so.6", "libssl.so.3"],
          versions: { "libc.so.6": ["GLIBC_2.28"] },
        },
      },
      /loads libssl\.so\.3 from the host/,
    ],
    [{ nessa: { ...GLIBC_228, machine: "aarch64" } }, /built for aarch64, not x86_64/],
    [
      {
        extra: {
          "codex-acp/vendor/tool": elfBytes({
            needed: ["libstdc++.so.6"],
            versions: { "libstdc++.so.6": ["GLIBCXX_3.4.30"] },
          }),
        },
      },
      /GLIBCXX_3\.4\.30, newer than GLIBCXX_3\.4\.25/,
    ],
    [{ target: "aarch64-unknown-linux-gnu" }, /prepared for aarch64-unknown-linux-gnu/],
    [{ helper: false }, /missing required executable: nessa-terminal-helper/],
    [
      { executables: ["node", "nessa", "nessa-mcp"] },
      /does not list required executable: nessa-terminal-helper/,
    ],
  ]
  for (const [options, refusal] of refusals)
    assert.throws(() => inspectHostRuntime(runtime(t, options), TARGET), refusal)
})

test("refuses a runtime that changed after it was prepared", (t) => {
  const root = runtime(t)
  write(root, "web/desktop.html", "<!doctype html><p>changed")
  assert.throws(() => inspectHostRuntime(root, TARGET), /fingerprint does not match/)
  const linked = runtime(t)
  const outside = join(scratch(t, "nessa-host-outside-"), "secret")
  writeFileSync(outside, "secret")
  symlinkSync(outside, join(linked, "outside"))
  assert.throws(() => inspectHostRuntime(linked, TARGET), /must stay inside the bundle/)
})

test("an archive member must sit under the runtime root", () => {
  for (const member of [
    "./",
    "./nessa",
    "./web/assets/",
    "./claude-acp/node_modules/.bin/agent",
  ])
    assert.equal(memberStaysInRoot(member), true, member)
  for (const member of ["nessa", "/etc/passwd", "./../nessa", "./web/../../x", ".//x"])
    assert.equal(memberStaysInRoot(member), false, member)
})

test(
  "a bundle's version.txt must name the version it is described for",
  GNU_TAR,
  async (t) => {
    const directory = scratch(t, "nessa-host-stale-")
    for (const [target, root] of [
      [TARGET, runtime(t)],
      [ARM, runtime(t, { machine: "aarch64", target: ARM })],
    ])
      await pack({ runtime: root, target, version: "0.2.9", into: directory, mtime: "1" })
    for (const target of [TARGET, ARM])
      renameSync(
        join(directory, hostBundleName("0.2.9", target)),
        join(directory, hostBundleName(VERSION, target)),
      )
    await assert.rejects(
      writeHostManifest({ directory, version: VERSION }),
      /version\.txt says 0\.2\.9, not 0\.3\.0/,
    )
  },
)

test("a manifest is refused while a target's archive is missing", async (t) => {
  await assert.rejects(
    writeHostManifest({ directory: scratch(t, "nessa-host-empty-"), version: VERSION }),
    /every host target must be built/,
  )
})
