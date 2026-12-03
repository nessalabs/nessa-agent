import assert from "node:assert/strict"
import { execFileSync, spawnSync } from "node:child_process"
import { createHash } from "node:crypto"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readlinkSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import test from "node:test"
import { fileURLToPath, pathToFileURL } from "node:url"

const installer = fileURLToPath(
  new URL("../../docs/guides/headless-gateway/install-cloud-box", import.meta.url),
)

const sha256 = (file) => createHash("sha256").update(readFileSync(file)).digest("hex")

/** A released bundle holding a stand-in `nessa`, a tunnel stand-in, and a home. */
function release(t) {
  const root = mkdtempSync(join(tmpdir(), "nessa-install-"))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  const runtime = join(root, "runtime")
  mkdirSync(runtime)
  writeFileSync(join(runtime, "nessa"), "#!/bin/sh\necho Nessa\n", { mode: 0o755 })
  const bundle = join(root, "bundle.tar.zst")
  execFileSync("tar", ["--zstd", "-cf", bundle, "-C", runtime, "."])
  const cloudflared = join(root, "cloudflared")
  writeFileSync(cloudflared, "#!/bin/sh\n", { mode: 0o755 })
  const home = join(root, "home")
  mkdirSync(home)
  const install = (bundleSha = sha256(bundle), version = "1.2.3") =>
    spawnSync(
      "bash",
      [
        installer,
        pathToFileURL(bundle).href,
        bundleSha,
        version,
        pathToFileURL(cloudflared).href,
        sha256(cloudflared),
      ],
      { encoding: "utf8", env: { ...process.env, HOME: home } },
    )
  return { box: join(home, ".nessa-box"), bundle, install }
}

test("a matching bundle is unpacked, marked complete and switched in, and reused", (t) => {
  const { box, bundle, install } = release(t)
  const first = install()
  assert.equal(first.status, 0, first.stderr)
  const name = `1.2.3-${sha256(bundle).slice(0, 8)}`
  assert.deepEqual(JSON.parse(first.stdout), { runtime: name })
  assert.equal(readlinkSync(join(box, "runtime")), `versions/${name}`)
  assert.ok(existsSync(join(box, "versions", name, ".complete")))
  assert.ok(existsSync(join(box, "bin", "cloudflared")))
  assert.equal(install().status, 0, "installing the same release again")
})

test("bytes that do not match the sha256 are refused and nothing is switched", (t) => {
  const { box, install } = release(t)
  assert.equal(install().status, 0)
  const before = readlinkSync(join(box, "runtime"))
  const tampered = install("c".repeat(64), "1.2.4")
  assert.notEqual(tampered.status, 0)
  assert.match(tampered.stderr, /does not match its sha256/)
  assert.equal(readlinkSync(join(box, "runtime")), before)
  assert.ok(!existsSync(join(box, "versions", "1.2.4-cccccccc")))
  assert.ok(!existsSync(join(box, "versions", "1.2.4-cccccccc.new")))
})

test("arguments that are not a sha256 or a version are refused before anything runs", (t) => {
  const { box, install } = release(t)
  assert.notEqual(install("not-a-sha").status, 0)
  assert.notEqual(install(undefined, "1.2.3; rm -rf ~").status, 0)
  assert.ok(!existsSync(box))
})
