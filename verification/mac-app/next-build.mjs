import { spawnSync } from "node:child_process"
import { readFileSync, readdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { runtimeFingerprint } from "../../scripts/desktop/runtime-fingerprint.mjs"

function run(command, args) {
  const ran = spawnSync(command, args, { encoding: "utf8" })
  if (ran.status !== 0) throw new Error(`${command} ${args.join(" ")}: ${ran.stderr}`)
  return ran.stdout + ran.stderr
}

export const signature = (path) =>
  /^CDHash=(\w+)$/m.exec(run("codesign", ["-d", "-vvv", path]))?.[1]

const resign = (path, more = []) =>
  run("codesign", [
    "--force",
    "--sign",
    "-",
    "--preserve-metadata=identifier,entitlements,flags",
    ...more,
    path,
  ])

function bundles(directory) {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    if (!entry.isDirectory()) return []
    const path = join(directory, entry.name)
    return [...bundles(path), ...(entry.name.endsWith(".app") ? [path] : [])]
  })
}

function renumber(app) {
  run("/usr/libexec/PlistBuddy", [
    "-c",
    "Set :CFBundleVersion 999",
    join(app, "Contents/Info.plist"),
  ])
  resign(app)
}

export function makeNextBuild(app) {
  const runtime = join(app, "Contents/Resources/runtime")
  const gateway = readdirSync(runtime, { recursive: true })
    .map((name) => join(runtime, name))
    .find((path) => /\/nessa$/.test(path))
  const before = [app, gateway].map(signature)
  const pages = /Page size=4096/.test(run("codesign", ["-d", "-vvv", gateway])) ? "16384" : "4096"
  resign(gateway, ["--pagesize", pages])
  for (const nested of bundles(app)) renumber(nested)
  const manifest = join(runtime, "manifest.json")
  writeFileSync(
    manifest,
    JSON.stringify({
      ...JSON.parse(readFileSync(manifest, "utf8")),
      fingerprint: runtimeFingerprint(runtime),
    }),
  )
  renumber(app)
  const after = [app, gateway].map(signature)
  if (after.some((hash, index) => hash === undefined || hash === before[index]))
    throw new Error("the next build has the signature of the one before it")
  return { before, after }
}
