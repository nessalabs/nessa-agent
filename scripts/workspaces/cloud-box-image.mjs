#!/usr/bin/env node
import assert from "node:assert/strict"
import { readFileSync, writeFileSync } from "node:fs"
import { setTimeout as sleep } from "node:timers/promises"
import { fileURLToPath } from "node:url"

export const releasePath =
  "crates/nessa-conversation/src/workspaces/infrastructure/release.rs"
const api = "https://boat.dev/api/v1"
const ready = new Set(["ready", "idle", "running"])

export function workspaceImage(source) {
  const image = source.match(/^const IMAGE: &str = "(bsh_[A-Za-z0-9_-]+)";$/m)?.[1]
  assert(image, "release.rs has no workspace IMAGE")
  return image
}

export function repin(source, image, revision) {
  assert(/^bsh_[A-Za-z0-9_-]+$/.test(image), `not a Boat image: ${image}`)
  assert(/^[0-9a-f]{40}$/.test(revision), `not a commit: ${revision}`)
  const pin =
    /\/\/\/ The Boat image a new Cloud Box is made from:[^]*?const CLOUD_BOX_IMAGE: &str = "bsh_[A-Za-z0-9_-]+";/
  assert(pin.test(source), "release.rs has no CLOUD_BOX_IMAGE")
  return source.replace(
    pin,
    `/// The Boat image a new Cloud Box is made from: the workspace image above\n/// with \`install-cloud-box\` run in it at ${revision}.\nconst CLOUD_BOX_IMAGE: &str = "${image}";`,
  )
}

export function installScript(revision, token) {
  return [
    "set -euo pipefail",
    "rm -rf /tmp/nessa-image",
    `git -c http.extraheader="AUTHORIZATION: basic $(printf 'x-access-token:%s' '${token}' | base64 -w0)" clone --quiet https://github.com/nessalabs/nessa-agent /tmp/nessa-image`,
    "cd /tmp/nessa-image",
    `git checkout --quiet ${revision}`,
    'eval "$(scripts/terminal/ghostty.sh)"',
    "node scripts/desktop/prepare-linux.mjs",
    "sudo docs/guides/headless-gateway/install-cloud-box src-tauri/runtime",
    "cd / && rm -rf /tmp/nessa-image",
  ].join("\n")
}

async function boat(token, path, method = "GET", body) {
  const response = await fetch(`${api}${path}`, {
    method,
    headers: {
      Authorization: `Bearer ${token}`,
      ...(body ? { "Content-Type": "application/json" } : {}),
    },
    body: body ? JSON.stringify(body) : undefined,
  })
  const text = await response.text()
  assert(
    response.ok,
    `${method} ${path} answered ${response.status}: ${text.slice(0, 500)}`,
  )
  return text ? JSON.parse(text) : {}
}

async function until(label, ms, check) {
  const deadline = Date.now() + ms
  for (;;) {
    const value = await check()
    if (value) return value
    assert(Date.now() < deadline, `${label} did not finish in ${ms / 60_000} minutes`)
    await sleep(10_000)
  }
}

async function main() {
  const token = process.env.BOAT_ACCESS_TOKEN
  const github = process.env.GITHUB_TOKEN
  const revision = process.env.REVISION
  assert(token, "BOAT_ACCESS_TOKEN is not set")
  assert(github, "GITHUB_TOKEN is not set")
  const source = readFileSync(releasePath, "utf8")
  const created = await boat(token, "/sandboxes", "POST", {
    from: workspaceImage(source),
    ttlSeconds: 7200,
  })
  const vm = created.sandbox.id
  console.log(`VM ${vm}`)
  try {
    await until("VM start", 15 * 60_000, async () =>
      ready.has(
        String((await boat(token, `/sandboxes/${vm}`)).sandbox.state).toLowerCase(),
      ),
    )
    const started = await boat(token, `/sandboxes/${vm}/commands`, "POST", {
      command: installScript(revision, github),
      detached: true,
    })
    const done = await until("install-cloud-box", 90 * 60_000, async () => {
      const status = await boat(
        token,
        `/sandboxes/${vm}/commands/${started.processId}?tailBytes=8000`,
      )
      return status.running ? null : status
    })
    console.log(done.stdout)
    console.error(done.stderr)
    assert.equal(done.exitCode, 0, "install-cloud-box failed")
    const name = `nessa-cloud-box-${revision.slice(0, 12)}`
    await boat(token, "/named-snapshots", "POST", { sandboxId: vm, name })
    const snapshot = await until("snapshot", 60 * 60_000, async () => {
      const { snapshot } = await boat(token, `/named-snapshots/${name}`)
      assert(!snapshot.error, `snapshot failed: ${snapshot.error}`)
      return snapshot.snapshotId ? snapshot : null
    })
    writeFileSync(releasePath, repin(source, snapshot.snapshotId, revision))
    console.log(`Cloud Box image ${snapshot.snapshotId}`)
  } finally {
    await boat(token, `/sandboxes/${vm}`, "DELETE").catch((error) =>
      console.error(error.message),
    )
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await main()
