import { spawnSync } from "node:child_process"
import { copyFileSync, mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"

export const DEVELOPMENT_IDENTITY = "NESSA_DEVELOPMENT_SIGNING_IDENTITY"

const LONGEST_SIGNING_MS = 120_000

export function developmentIdentities(output) {
  return [...output.matchAll(/^\s*\d+\) ([0-9A-F]{40}) "(Apple Development: .+)"$/gm)]
    .map(([, hash, name]) => ({ hash, name }))
    .sort((a, b) => order(a.name, b.name) || order(a.hash, b.hash))
}

function order(a, b) {
  return a < b ? -1 : a > b ? 1 : 0
}

export function developmentIdentity({
  environment,
  run = spawnSync,
  trial = signsATrialFile,
  write = (text) => process.stdout.write(text),
}) {
  const chosen = [
    "APPLE_SIGNING_IDENTITY",
    "NESSA_RUNTIME_SIGNING_IDENTITY",
    "APPLE_CERTIFICATE",
    "CI",
  ]
  if (chosen.some((name) => environment[name]?.trim())) return undefined
  const found = run("security", ["find-identity", "-v", "-p", "codesigning"], {
    encoding: "utf8",
  })
  const [identity] = found.status === 0 ? developmentIdentities(String(found.stdout)) : []
  if (!identity) {
    write(
      "→ no Apple Development certificate: macOS will ask again for every permission after this build\n",
    )
    return undefined
  }
  if (!trial(identity.hash, run)) {
    write(
      "→ the Apple Development certificate could not be used: macOS will ask again for every permission after this build\n",
    )
    return undefined
  }
  write("→ signing for this Mac with its Apple Development certificate\n")
  return identity.hash
}

function signsATrialFile(hash, run) {
  const folder = mkdtempSync(join(tmpdir(), "nessa-signing-"))
  try {
    const file = join(folder, "trial")
    copyFileSync("/usr/bin/true", file)
    return (
      run("codesign", ["--force", "--sign", hash, file], {
        stdio: "inherit",
        timeout: LONGEST_SIGNING_MS,
      }).status === 0
    )
  } finally {
    rmSync(folder, { recursive: true, force: true })
  }
}
