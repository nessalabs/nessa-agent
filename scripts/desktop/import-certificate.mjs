import { execFileSync } from "node:child_process"
import { randomUUID } from "node:crypto"
import { appendFileSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { pathToFileURL } from "node:url"

export function developerIdIdentity(output) {
  const found = [...output.matchAll(/^\s*\d+\)\s+([0-9A-F]{40})\s+"(.+)"\s*$/gim)].filter(
    ([, , name]) => name.startsWith("Developer ID Application:"),
  )
  if (found.length === 0)
    throw new Error(
      "The imported certificate is not a Developer ID Application certificate. " +
        "Apple notarizes bundles signed with one of those and no other kind.\n" +
        output,
    )
  if (found.length > 1)
    throw new Error(
      "More than one Developer ID Application certificate was imported. " +
        "Set APPLE_SIGNING_IDENTITY to name the one this release signs with.\n" +
        output,
    )
  const [, hash, name] = found[0]
  return { hash, name }
}

function exportVariable(name, value) {
  const delimiter = `ghenv-${randomUUID()}`
  appendFileSync(
    process.env.GITHUB_ENV,
    `${name}<<${delimiter}\n${value}\n${delimiter}\n`,
  )
}

function main() {
  const certificate = process.env.APPLE_CERTIFICATE?.trim()
  const password = process.env.APPLE_CERTIFICATE_PASSWORD ?? ""
  if (!certificate) {
    process.stdout.write(
      "→ no certificate to import; the runtime will be signed ad-hoc\n",
    )
    return
  }

  const unlock = randomUUID()
  const keychain = `nessa-signing-${process.pid}.keychain-db`
  const scratch = mkdtempSync(join(tmpdir(), "nessa-signing-"))
  const pkcs12 = join(scratch, "certificate.p12")

  execFileSync("security", ["create-keychain", "-p", unlock, keychain])
  exportVariable("NESSA_SIGNING_KEYCHAIN", keychain)

  try {
    writeFileSync(pkcs12, Buffer.from(certificate, "base64"), { mode: 0o600 })
    execFileSync("security", ["set-keychain-settings", keychain])
    execFileSync("security", ["unlock-keychain", "-p", unlock, keychain])
    execFileSync("security", [
      "import",
      pkcs12,
      "-k",
      keychain,
      "-P",
      password,
      "-T",
      "/usr/bin/codesign",
    ])
    execFileSync("security", [
      "set-key-partition-list",
      "-S",
      "apple-tool:,apple:,codesign:",
      "-s",
      "-k",
      unlock,
      keychain,
    ])
    const existing = [
      ...execFileSync("security", ["list-keychains", "-d", "user"])
        .toString()
        .matchAll(/"([^"]+)"/g),
    ].map(([, path]) => path)
    execFileSync("security", [
      "list-keychains",
      "-d",
      "user",
      "-s",
      keychain,
      ...existing,
    ])

    const named = process.env.APPLE_SIGNING_IDENTITY?.trim() || undefined
    const found = named
      ? undefined
      : developerIdIdentity(
          execFileSync(
            "security",
            ["find-identity", "-v", "-p", "codesigning", keychain],
            { encoding: "utf8" },
          ),
        )
    const identity = named ?? found.name
    if (!named) exportVariable("APPLE_SIGNING_IDENTITY", identity)
    exportVariable("NESSA_RUNTIME_SIGNING_IDENTITY", found?.hash ?? named)
    process.stdout.write(
      `→ imported a Developer ID certificate; signing with ${identity}\n`,
    )
  } catch (failure) {
    try {
      execFileSync("security", ["delete-keychain", keychain])
    } catch {
      process.stderr.write(
        `Could not delete ${keychain} after a failed import; the workflow's cleanup step will try again.\n`,
      )
    }
    throw failure
  } finally {
    rmSync(scratch, { recursive: true, force: true })
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main()
