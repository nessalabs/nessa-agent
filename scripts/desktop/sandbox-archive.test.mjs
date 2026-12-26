import assert from "node:assert/strict"
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { test } from "node:test"
import { minisignKeyPair, minisignSign } from "./minisign-fixture.mjs"
import {
  SANDBOX_MANIFEST,
  sandboxArchiveName,
  verifySandboxRelease,
  writeSandboxManifest,
} from "./sandbox-archive.mjs"

const VERSION = "1.2.3"

async function released(t) {
  const directory = mkdtempSync(join(tmpdir(), "nessa-sandbox-archive-"))
  t.after(() => rmSync(directory, { recursive: true, force: true }))
  const archive = join(directory, sandboxArchiveName(VERSION))
  writeFileSync(archive, "the archive")
  const key = minisignKeyPair()
  await writeSandboxManifest({ directory, version: VERSION })
  const manifest = join(directory, SANDBOX_MANIFEST)
  const sign = () =>
    writeFileSync(`${manifest}.sig`, minisignSign(key, readFileSync(manifest)))
  const verify = (version = VERSION) =>
    verifySandboxRelease({ directory, version, publicKeyText: key.publicKeyText })
  return { directory, archive, manifest, sign, verify }
}

test("[AWSIMG-006|test|released-and-signed] a release's sandbox archive verifies against its signed manifest", async (t) => {
  const release = await released(t)
  await assert.rejects(release.verify(), /nothing signed/)
  release.sign()
  const { archive } = await release.verify()
  assert.equal(archive.file, "nessa-sandbox-1.2.3-linux-aarch64.tar.gz")
  assert.match(archive.sha256, /^[0-9a-f]{64}$/)
  assert.equal(archive.size, 11)
  await assert.rejects(release.verify("1.2.4"), /not 1 for 1\.2\.4/)
})

test("[AWSIMG-006|test|other-bytes-are-refused] a changed or missing archive is refused", async (t) => {
  const release = await released(t)
  release.sign()
  writeFileSync(release.archive, "another one")
  await assert.rejects(release.verify(), /says sha256/)
  rmSync(release.archive)
  await assert.rejects(release.verify(), /is not in/)
})
