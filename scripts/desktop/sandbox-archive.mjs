import { lstatSync, readFileSync, writeFileSync } from "node:fs"
import { join, resolve } from "node:path"
import { pathToFileURL } from "node:url"
import { option } from "./cli.mjs"
import { readSignedManifest, sha256File } from "./host-bundle.mjs"

export const SANDBOX_MANIFEST = "sandbox-manifest.json"
const SCHEMA = 1

export function sandboxArchiveName(version) {
  return `nessa-sandbox-${version}-linux-aarch64.tar.gz`
}

async function described(directory, file) {
  const archive = join(directory, file)
  const size = lstatSync(archive, { throwIfNoEntry: false })?.size
  if (!size) throw new Error(`${file} is not in ${directory}`)
  return { file, sha256: await sha256File(archive), size }
}

export async function writeSandboxManifest({ directory, version }) {
  const manifest = {
    schema: SCHEMA,
    version,
    archive: await described(directory, sandboxArchiveName(version)),
  }
  writeFileSync(
    join(directory, SANDBOX_MANIFEST),
    `${JSON.stringify(manifest, null, 2)}\n`,
  )
  return manifest
}

export async function verifySandboxRelease({ directory, version, publicKeyText }) {
  const manifest = readSignedManifest(directory, SANDBOX_MANIFEST, publicKeyText)
  if (manifest.schema !== SCHEMA || manifest.version !== version)
    throw new Error(
      `${SANDBOX_MANIFEST} is schema ${manifest.schema} for ${manifest.version}, not ${SCHEMA} for ${version}`,
    )
  const found = await described(directory, sandboxArchiveName(version))
  for (const [name, value] of Object.entries(found))
    if (manifest.archive?.[name] !== value)
      throw new Error(
        `${SANDBOX_MANIFEST} says ${name} ${manifest.archive?.[name]}; the archive's is ${value}`,
      )
  return manifest
}

async function main() {
  const root = resolve(import.meta.dirname, "../..")
  const args = process.argv.slice(2)
  const config = JSON.parse(
    readFileSync(resolve(root, "src-tauri/tauri.conf.json"), "utf8"),
  )
  const version = option(args, "version", config.version)
  const directory = resolve(root, option(args, "directory", "sandbox-staging"))
  if (args[0] === "name") {
    console.log(sandboxArchiveName(version))
  } else if (args[0] === "manifest") {
    console.log(
      JSON.stringify(await writeSandboxManifest({ directory, version }), null, 2),
    )
  } else if (args[0] === "verify") {
    const keyFile = option(args, "public-key-file", undefined)
    const publicKeyText = keyFile
      ? readFileSync(resolve(keyFile), "utf8")
      : config.plugins.updater.pubkey
    await verifySandboxRelease({ directory, version, publicKeyText })
    console.error(`  ${SANDBOX_MANIFEST} in ${directory} verifies for ${version}`)
  } else {
    console.error("Usage: sandbox-archive.mjs name|manifest|verify [--directory DIR]")
    process.exit(2)
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href)
  await main().catch((failure) => {
    console.error(failure.message)
    process.exit(1)
  })
