import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"
import {
  RELEASE_TARGETS,
  bundleDirectory,
  diskImageAssetName,
  releaseAssetUrl,
  releasePlatforms,
  releaseTarget,
  releaseUpdaterManifest,
  signatureBlock,
  stagedAssets,
  updaterArtifacts,
  hostTargetOfArch,
} from "./release-assets.mjs"

const config = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"))

function signature(comment) {
  const bytes = Buffer.concat([
    Buffer.from("ED", "latin1"),
    Buffer.alloc(72, comment.charCodeAt(0) || 1),
  ])
  return Buffer.from(
    `untrusted comment: signature from tauri secret key\n` +
      `${bytes.toString("base64")}\n` +
      `trusted comment: ${comment}\n` +
      `${Buffer.alloc(64, 7).toString("base64")}\n`,
  ).toString("base64")
}

function signaturesFor(targets) {
  return Object.fromEntries(
    targets.flatMap((target) =>
      updaterArtifacts("Nessa", "0.1.0", target).map(({ key }) => [key, signature(key)]),
    ),
  )
}

test("a release builds each architecture on its own, and no universal", () => {
  assert.deepEqual(RELEASE_TARGETS, [
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "x86_64-unknown-linux-gnu",
  ])
  assert.equal(releaseTarget("aarch64-apple-darwin"), "darwin-aarch64")
  assert.equal(releaseTarget("x86_64-apple-darwin"), "darwin-x86_64")
  assert.equal(releaseTarget("x86_64-unknown-linux-gnu"), "linux-x86_64")
  assert.throws(() => releaseTarget("universal-apple-darwin"), /No release is built/)
  assert.throws(() => releaseTarget("aarch64-unknown-linux-gnu"), /No release is built/)
  assert.throws(() => releaseTarget("toString"), /No release is built/)
})

test("every update artifact publishes under its own name and key", () => {
  const artifacts = RELEASE_TARGETS.flatMap((target) =>
    updaterArtifacts("Nessa", "0.1.0", target),
  )
  assert.deepEqual(
    artifacts.map(({ key, published }) => [key, published]),
    [
      ["darwin-aarch64", "Nessa_0.1.0_darwin-aarch64.app.tar.gz"],
      ["darwin-x86_64", "Nessa_0.1.0_darwin-x86_64.app.tar.gz"],
      ["linux-x86_64-deb", "Nessa_0.1.0_amd64.deb"],
    ],
  )
  assert.equal(new Set(artifacts.map(({ key }) => key)).size, artifacts.length)
  const published = RELEASE_TARGETS.flatMap((target) =>
    stagedAssets("Nessa", "0.1.0", target).map((asset) => asset.published),
  )
  assert.equal(new Set(published).size, published.length)
  assert.deepEqual(
    ["aarch64-apple-darwin", "x86_64-apple-darwin"].map((target) =>
      diskImageAssetName("Nessa", "0.1.0", target),
    ),
    ["Nessa_0.1.0_aarch64.dmg", "Nessa_0.1.0_x64.dmg"],
  )
})

test("staging reads the paths a targeted build actually writes", () => {
  assert.equal(
    bundleDirectory("aarch64-apple-darwin"),
    "target/aarch64-apple-darwin/release/bundle",
  )
  assert.deepEqual(stagedAssets("Nessa", "0.1.0", "x86_64-apple-darwin"), [
    {
      built: "target/x86_64-apple-darwin/release/bundle/macos/Nessa.app.tar.gz",
      published: "Nessa_0.1.0_darwin-x86_64.app.tar.gz",
    },
    {
      built: "target/x86_64-apple-darwin/release/bundle/macos/Nessa.app.tar.gz.sig",
      published: "Nessa_0.1.0_darwin-x86_64.app.tar.gz.sig",
    },
    {
      built: "target/x86_64-apple-darwin/release/bundle/dmg/Nessa_0.1.0_x64.dmg",
      published: "Nessa_0.1.0_x64.dmg",
    },
  ])
  const linux = "target/x86_64-unknown-linux-gnu/release/bundle"
  assert.deepEqual(stagedAssets("Nessa", "0.1.0", "x86_64-unknown-linux-gnu"), [
    { built: `${linux}/deb/Nessa_0.1.0_amd64.deb`, published: "Nessa_0.1.0_amd64.deb" },
    {
      built: `${linux}/deb/Nessa_0.1.0_amd64.deb.sig`,
      published: "Nessa_0.1.0_amd64.deb.sig",
    },
  ])
})

test("artifact URLs point at the release the tag creates", () => {
  assert.equal(
    releaseAssetUrl(
      "nessalabs/nessa-agent",
      "v0.1.0",
      "Nessa_0.1.0_darwin-aarch64.app.tar.gz",
    ),
    "https://github.com/nessalabs/nessa-agent/releases/download/v0.1.0/Nessa_0.1.0_darwin-aarch64.app.tar.gz",
  )
})

test("one manifest describes every architecture and package format", () => {
  const manifest = releaseUpdaterManifest({
    productName: "Nessa",
    version: "0.1.0",
    tag: "v0.1.0",
    repository: "nessalabs/nessa-agent",
    targets: RELEASE_TARGETS,
    signatures: signaturesFor(RELEASE_TARGETS),
    notes: "Nessa 0.1.0",
    published: "2026-09-18T12:00:00.000Z",
  })
  assert.deepEqual(Object.keys(manifest.platforms), [
    "darwin-aarch64",
    "darwin-x86_64",
    "linux-x86_64-deb",
  ])
  assert.equal(manifest.version, "0.1.0")
  assert.equal(new Date(manifest.pub_date).toISOString(), manifest.pub_date)
  assert.equal(
    manifest.platforms["darwin-x86_64"].url,
    "https://github.com/nessalabs/nessa-agent/releases/download/v0.1.0/Nessa_0.1.0_darwin-x86_64.app.tar.gz",
  )
  assert.equal(
    manifest.platforms["linux-x86_64-deb"].url,
    "https://github.com/nessalabs/nessa-agent/releases/download/v0.1.0/Nessa_0.1.0_amd64.deb",
  )
  for (const [key, entry] of Object.entries(manifest.platforms))
    assert.equal(entry.signature, signature(key))
})

test("a missing platform stops the manifest rather than shrinking it", () => {
  const release = {
    productName: "Nessa",
    version: "0.1.0",
    tag: "v0.1.0",
    repository: "nessalabs/nessa-agent",
    targets: RELEASE_TARGETS,
  }
  const withoutIntel = signaturesFor(RELEASE_TARGETS)
  delete withoutIntel["darwin-x86_64"]
  assert.throws(
    () => releasePlatforms({ ...release, signatures: withoutIntel }),
    /No signature for darwin-x86_64/,
  )
  const withoutDeb = signaturesFor(RELEASE_TARGETS)
  delete withoutDeb["linux-x86_64-deb"]
  assert.throws(
    () => releasePlatforms({ ...release, signatures: withoutDeb }),
    /No signature for linux-x86_64-deb/,
  )
})

test("an empty or garbled signature file is refused before it is published", () => {
  assert.equal(signatureBlock(`${signature("ok")}\n`, "a.sig"), signature("ok"))
  assert.throws(() => signatureBlock("   \n", "a.sig"), /is empty/)
  assert.throws(
    () => signatureBlock("not base64 at all!!", "a.sig"),
    /not base64|minisign signature/,
  )
  assert.throws(
    () => signatureBlock(Buffer.from("hello").toString("base64"), "a.sig"),
    /minisign signature/,
  )
})

test("a sidecar with no signature in it is refused, however it is dressed up", () => {
  const header = "untrusted comment: signature from tauri secret key\n"

  assert.throws(
    () => signatureBlock(Buffer.from(header).toString("base64"), "a.sig"),
    /no signature after it/,
  )
  assert.throws(
    () =>
      signatureBlock(
        Buffer.from(`${header}not a signature\n`).toString("base64"),
        "a.sig",
      ),
    /not base64|truncated/,
  )
  const short = Buffer.concat([Buffer.from("ED", "latin1"), Buffer.alloc(30, 9)])
  assert.throws(
    () =>
      signatureBlock(
        Buffer.from(`${header}${short.toString("base64")}\n`).toString("base64"),
        "a.sig",
      ),
    /truncated/,
  )
  const wrong = Buffer.concat([Buffer.from("XX", "latin1"), Buffer.alloc(72, 9)])
  assert.throws(
    () =>
      signatureBlock(
        Buffer.from(`${header}${wrong.toString("base64")}\n`).toString("base64"),
        "a.sig",
      ),
    /ed25519/,
  )
  assert.throws(
    () => signatureBlock(`${signature("ok")}!!!not base64!!!`, "a.sig"),
    /not base64/,
  )
})

test("a signature this release process actually produces is accepted", () => {
  const real =
    "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVUMTJRSTRJZS9UL1J3WDJCWWh6NXFtL2RzS1FqQVZ1Z2dGeWpQTXc2ZEk5dXdHSllVdDlPRXRnY0N1aUNRQWdhR0xlSWpiZ3ltcEJhS0FjM1NjRG5FZFp6RFFISEJTdWdBPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzg5Njk4NjU4CWZpbGU6cGF5bG9hZC5iaW4KUWVxMzZhaG1uODlyNkJrUHhWbGxYRitTU2twc0pCNGs2ay8yMVRKTmZOUGNmWlhRQm9ZQU4vT0ZDeWgzSWJMSlZ3ZjhyTEwrMDVyZzJoQnFHTjU1RFE9PQo="

  assert.equal(signatureBlock(`${real}\n`, "a.sig"), real)
})

test("published names follow the shipped product and version", () => {
  assert.deepEqual(
    RELEASE_TARGETS.flatMap((target) =>
      updaterArtifacts(config.productName, config.version, target).map(
        ({ published }) => published,
      ),
    ),
    [
      `Nessa_${config.version}_darwin-aarch64.app.tar.gz`,
      `Nessa_${config.version}_darwin-x86_64.app.tar.gz`,
      `Nessa_${config.version}_amd64.deb`,
    ],
  )
  assert.equal(config.bundle.createUpdaterArtifacts, true)
})

test("the manifest publishes no notes unless a release says something", () => {
  const source = readFileSync("scripts/desktop/release-assets.mjs", "utf8")
  assert.match(source, /notes: option\(args, "notes", ""\)/)

  const workflow = readFileSync(".github/workflows/release.yml", "utf8")
  const manifestStep = workflow.slice(workflow.indexOf("release-assets.mjs manifest"))
  assert.doesNotMatch(
    manifestStep.slice(0, 400),
    /--notes\b/,
    "the workflow now passes notes; the panel's empty-notes case is no longer what ships",
  )
})

test("each host bundle names the Node arch it is built on, and no other arch has one", () => {
  assert.equal(hostTargetOfArch("x64"), "x86_64-unknown-linux-gnu")
  assert.equal(hostTargetOfArch("arm64"), "aarch64-unknown-linux-gnu")
  assert.equal(hostTargetOfArch("ia32"), undefined)
})
