import assert from "node:assert/strict"
import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { basename, join } from "node:path"
import test from "node:test"
import { runtimeFingerprint } from "./runtime-fingerprint.mjs"
import { runtimeExecutables } from "./runtime-layout.mjs"
import { verifyMacosBundle } from "./verify-macos-bundle.mjs"

const SIGNED_OUTPUT = `Executable=/Nessa.app/Contents/Resources/runtime/nessa
CodeDirectory v=20500 size=100 flags=0x10000(runtime) hashes=1+1 location=embedded
Authority=Developer ID Application: Nessa Labs (ABCDE12345)
Timestamp=19 Sep 2026 at 23:30:03
`

function macosBundleFixture(
  t,
  { omitHelperFile = false, omitHelperManifest = false, helperMode = 0o755 } = {},
) {
  const release = mkdtempSync(join(tmpdir(), "nessa-macos-bundle-"))
  t.after(() => rmSync(release, { recursive: true, force: true }))
  const app = join(release, "bundle/macos/Nessa.app")
  const runtime = join(app, "Contents/Resources/runtime")
  const macos = join(app, "Contents/MacOS")
  mkdirSync(runtime, { recursive: true })
  mkdirSync(macos, { recursive: true })
  writeFileSync(join(macos, "nessa-app-host"), "host", { mode: 0o755 })

  const all = Object.values(runtimeExecutables("darwin"))
  for (const name of all) {
    if (omitHelperFile && name === "nessa-terminal-helper") continue
    const mode = name === "nessa-terminal-helper" ? helperMode : 0o755
    writeFileSync(join(runtime, name), name, { mode })
  }
  const listed = omitHelperManifest
    ? all.filter((name) => name !== "nessa-terminal-helper")
    : all
  const fingerprint = runtimeFingerprint(runtime)
  writeFileSync(
    join(runtime, "manifest.json"),
    JSON.stringify({ executables: listed, fingerprint }),
  )
  return {
    app,
    release,
    config: { productName: "Nessa", version: "0.2.2", bundle: { targets: "app" } },
  }
}

function fakeMacosRun(calls) {
  return (command, args) => {
    calls.push([command, ...args])
    if (command === "/usr/bin/codesign") return "<plist/>"
    if (command === "/usr/bin/plutil") {
      if (args.at(-1) === "-")
        return JSON.stringify({ "com.apple.security.automation.apple-events": true })
      return JSON.stringify({ NSAppleEventsUsageDescription: "ok" })
    }
    return ""
  }
}

test("macOS bundle verification requires nessa-terminal-helper in runtime and manifest.json", (t) => {
  const valid = macosBundleFixture(t)
  const calls = []
  verifyMacosBundle({
    ...valid,
    environment: { NESSA_BUILD_BUNDLES: "app" },
    run: fakeMacosRun(calls),
  })
  assert.ok(
    calls.some(([command, flag]) => command === "codesign" && flag === "--verify"),
  )

  const missingFile = macosBundleFixture(t, { omitHelperFile: true })
  assert.throws(
    () =>
      verifyMacosBundle({
        ...missingFile,
        environment: { NESSA_BUILD_BUNDLES: "app" },
        run: fakeMacosRun([]),
      }),
    /missing required executable: nessa-terminal-helper/,
  )

  const missingManifest = macosBundleFixture(t, { omitHelperManifest: true })
  assert.throws(
    () =>
      verifyMacosBundle({
        ...missingManifest,
        environment: { NESSA_BUILD_BUNDLES: "app" },
        run: fakeMacosRun([]),
      }),
    /does not list required executable: nessa-terminal-helper/,
  )

  if (process.platform !== "win32") {
    const nonExec = macosBundleFixture(t, { helperMode: 0o644 })
    chmodSync(
      join(nonExec.app, "Contents/Resources/runtime/nessa-terminal-helper"),
      0o644,
    )
    assert.throws(
      () =>
        verifyMacosBundle({
          ...nonExec,
          environment: { NESSA_BUILD_BUNDLES: "app" },
          run: fakeMacosRun([]),
        }),
      /not executable: nessa-terminal-helper/,
    )
  }
})

test("signed macOS bundle verification checks codesign display for nessa-terminal-helper", (t) => {
  const valid = macosBundleFixture(t)
  const checked = []
  verifyMacosBundle({
    ...valid,
    environment: {
      NESSA_BUILD_BUNDLES: "app",
      APPLE_SIGNING_IDENTITY: "Developer ID Application: Nessa Labs (ABCDE12345)",
    },
    run: fakeMacosRun([]),
    runCapture(command, args) {
      checked.push([command, basename(args.at(-1))])
      return { status: 0, stdout: "", stderr: SIGNED_OUTPUT }
    },
  })
  assert.deepEqual(
    checked.map(([, name]) => name),
    ["node", "nessa", "nessa-mcp", "nessa-terminal-helper"],
  )
})
