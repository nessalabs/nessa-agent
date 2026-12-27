import { execFileSync } from "node:child_process"
import { existsSync, readFileSync } from "node:fs"
import { resolve } from "node:path"
import { pathToFileURL } from "node:url"
import { bundleArchitecture, includesBundle } from "./bundle-architecture.mjs"

export function submissionArguments(diskImage, { keyPath, keyId, issuer }) {
  const missing = Object.entries({ keyPath, keyId, issuer })
    .filter(([, value]) => !value?.trim())
    .map(([name]) => name)
  if (missing.length > 0)
    throw new Error(`Cannot notarize the disk image without: ${missing.join(", ")}`)
  return [
    "submit",
    diskImage,
    "--key",
    keyPath,
    "--key-id",
    keyId,
    "--issuer",
    issuer,
    "--wait",
  ]
}

export function diskImageToNotarize({ environment, root, architecture }) {
  if (!environment.APPLE_API_KEY?.trim()) return undefined
  const config = JSON.parse(readFileSync(resolve(root, "src-tauri/tauri.conf.json")))
  if (!includesBundle(environment.NESSA_BUILD_BUNDLES, config.bundle.targets, "dmg"))
    return undefined
  const target = environment.NESSA_BUILD_TARGET
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], {
      cwd: root,
      encoding: "utf8",
    }),
  )
  const release = target
    ? resolve(metadata.target_directory, target, "release")
    : resolve(metadata.target_directory, "release")
  return resolve(
    release,
    `bundle/dmg/${config.productName}_${config.version}_${bundleArchitecture(target, architecture)}.dmg`,
  )
}

function main() {
  const root = resolve(import.meta.dirname, "../..")
  const diskImage = diskImageToNotarize({
    environment: process.env,
    root,
    architecture: process.arch,
  })
  if (!diskImage) {
    process.stdout.write("→ no notarized disk image to staple\n")
    return
  }
  if (!existsSync(diskImage)) throw new Error(`macOS disk image is absent: ${diskImage}`)

  execFileSync(
    "xcrun",
    [
      "notarytool",
      ...submissionArguments(diskImage, {
        keyPath: process.env.APPLE_API_KEY_PATH,
        keyId: process.env.APPLE_API_KEY,
        issuer: process.env.APPLE_API_ISSUER,
      }),
    ],
    { stdio: "inherit" },
  )
  execFileSync("xcrun", ["stapler", "staple", diskImage], { stdio: "inherit" })
  process.stdout.write("→ disk image notarized and stapled\n")
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main()
