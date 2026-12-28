import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { basename, resolve } from "node:path"
import { pathToFileURL } from "node:url"
import {
  bundleArchitecture,
  linuxBundleArchitecture,
  linuxBundles,
} from "./bundle-architecture.mjs"
import { option } from "./cli.mjs"
import { releaseManifest, updaterTarget } from "./updater-manifest.mjs"

const TARGET_PLATFORMS = {
  "aarch64-apple-darwin": { platform: "darwin", arch: "arm64", bundles: "app,dmg" },
  "x86_64-apple-darwin": { platform: "darwin", arch: "x64", bundles: "app,dmg" },
  "x86_64-unknown-linux-gnu": { platform: "linux", arch: "x64", bundles: "deb" },
}

export const RELEASE_TARGETS = Object.keys(TARGET_PLATFORMS)

function targetPlatform(target) {
  if (!Object.hasOwn(TARGET_PLATFORMS, target))
    throw new Error(`No release is built for ${target}`)
  return TARGET_PLATFORMS[target]
}

export function releaseTarget(target) {
  const { platform, arch } = targetPlatform(target)
  return updaterTarget(platform, arch)
}

export function releaseBundles(target) {
  return targetPlatform(target).bundles
}

export function bundleDirectory(target) {
  return `target/${target}/release/bundle`
}

export function updaterArtifacts(productName, version, target) {
  const directory = bundleDirectory(target)
  const key = releaseTarget(target)
  if (targetPlatform(target).platform === "darwin")
    return [
      {
        key,
        built: `${directory}/macos/${productName}.app.tar.gz`,
        published: `${productName}_${version}_${key}.app.tar.gz`,
      },
    ]
  const packages = linuxBundles(productName, version, linuxBundleArchitecture(target))
  return releaseBundles(target)
    .split(",")
    .map((bundle) => ({
      key: `${key}-${bundle}`,
      built: `${directory}/${packages[bundle]}`,
      published: basename(packages[bundle]),
    }))
}

export function diskImageAssetName(productName, version, target) {
  return `${productName}_${version}_${bundleArchitecture(target, undefined)}.dmg`
}

export function stagedAssets(productName, version, target) {
  const updates = updaterArtifacts(productName, version, target).flatMap(
    ({ built, published }) => [
      { built, published },
      { built: `${built}.sig`, published: `${published}.sig` },
    ],
  )
  if (targetPlatform(target).platform !== "darwin") return updates
  const image = diskImageAssetName(productName, version, target)
  return [
    ...updates,
    { built: `${bundleDirectory(target)}/dmg/${image}`, published: image },
  ]
}

const HOST_TARGETS = {
  "x86_64-unknown-linux-gnu": {
    key: "linux-x86_64",
    machine: "x86_64",
    arch: "x64",
    glibc: "2.28",
  },
  "aarch64-unknown-linux-gnu": {
    key: "linux-aarch64",
    machine: "aarch64",
    arch: "arm64",
    glibc: "2.28",
  },
}

export const HOST_BUNDLE_TARGETS = Object.keys(HOST_TARGETS)

export const HOST_MANIFEST = "host-manifest.json"

export function hostTargetOfArch(arch) {
  return Object.keys(HOST_TARGETS).find((target) => HOST_TARGETS[target].arch === arch)
}

export function hostTarget(target) {
  if (!Object.hasOwn(HOST_TARGETS, target))
    throw new Error(`No host bundle is built for ${target}`)
  return HOST_TARGETS[target]
}

export function hostBundleName(version, target) {
  return `nessa-host-${version}-${hostTarget(target).key}.tar.zst`
}

export function releaseAssetUrl(repository, tag, name) {
  return `https://github.com/${repository}/releases/download/${encodeURIComponent(tag)}/${encodeURIComponent(name)}`
}

function strictBase64(encoded, source, what) {
  const bytes = Buffer.from(encoded, "base64")
  const canonical = bytes.toString("base64").replace(/=+$/, "")
  if (canonical !== encoded.replace(/=+$/, ""))
    throw new Error(`${source}: ${what} is not base64`)
  return bytes
}

const SIGNATURE_BYTES = 74

export function signatureBlock(text, source) {
  const encoded = text.trim()
  if (!encoded) throw new Error(`${source} is empty: nothing signed this artifact`)

  const decoded = strictBase64(encoded, source, "the file").toString("utf8")
  const lines = decoded.split("\n")
  if (!lines[0]?.startsWith("untrusted comment:"))
    throw new Error(`${source} does not contain a minisign signature block`)

  const signature = lines[1]?.trim()
  if (!signature)
    throw new Error(
      `${source} has a comment and no signature after it: nothing signed this artifact`,
    )
  const bytes = strictBase64(signature, source, "the signature")
  if (bytes.length !== SIGNATURE_BYTES)
    throw new Error(
      `${source} carries ${bytes.length} bytes of signature, not ${SIGNATURE_BYTES}: it is truncated`,
    )

  const algorithm = bytes.subarray(0, 2).toString("latin1")
  if (algorithm !== "Ed" && algorithm !== "ED")
    throw new Error(`${source} is not an ed25519 signature (algorithm ${algorithm})`)

  return encoded
}

export function releasePlatforms({
  productName,
  version,
  tag,
  repository,
  targets,
  signatures,
}) {
  return Object.fromEntries(
    targets.flatMap((target) =>
      updaterArtifacts(productName, version, target).map(({ key, published }) => {
        const signature = Object.hasOwn(signatures, key) ? signatures[key] : undefined
        if (!signature)
          throw new Error(
            `No signature for ${key}. Every platform and package format in a release ` +
              `must be in its manifest: one that is missing cannot update, and reports ` +
              `itself as already up to date.`,
          )
        return [key, { signature, url: releaseAssetUrl(repository, tag, published) }]
      }),
    ),
  )
}

export function releaseUpdaterManifest({
  productName,
  version,
  tag,
  repository,
  targets,
  signatures,
  notes,
  published,
}) {
  return releaseManifest({
    version,
    notes,
    platforms: releasePlatforms({
      productName,
      version,
      tag,
      repository,
      targets,
      signatures,
    }),
    published,
  })
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main()

function main() {
  const root = resolve(import.meta.dirname, "../..")
  const args = process.argv.slice(2)
  const [command] = args
  const config = JSON.parse(
    readFileSync(resolve(root, "src-tauri/tauri.conf.json"), "utf8"),
  )
  if (command !== "stage" && command !== "manifest") {
    console.error(`Usage: release-assets.mjs stage|manifest [options]`)
    process.exit(2)
  }
  try {
    if (command === "stage") stage(root, args, config)
    else manifest(root, args, config)
  } catch (failure) {
    console.error(failure.message)
    process.exit(1)
  }
}

function stage(root, args, config) {
  const target = option(args, "target", undefined)
  if (!target) throw new Error("--target is required")
  const into = resolve(root, option(args, "into", "release-staging"))
  mkdirSync(into, { recursive: true })
  for (const asset of stagedAssets(config.productName, config.version, target)) {
    if (!existsSync(resolve(root, asset.built)))
      throw new Error(
        `The build produced no ${asset.built}.\n` +
          `A missing .sig means the bundler had no TAURI_SIGNING_PRIVATE_KEY and signed\n` +
          `nothing; a missing archive or disk image means the macOS row's bundles did\n` +
          `not ask for it, and a missing .deb means the Linux build made none.`,
      )
    copyFileSync(resolve(root, asset.built), resolve(into, asset.published))
    console.error(`  ${asset.built} -> ${asset.published}`)
  }
}

function manifest(root, args, config) {
  const directory = resolve(root, option(args, "directory", "release-assets"))
  const tag = option(args, "tag", process.env.GITHUB_REF_NAME)
  const repository = option(args, "repository", process.env.GITHUB_REPOSITORY)
  if (!tag) throw new Error("--tag is required")
  if (!repository) throw new Error("--repository is required")
  const targets = option(args, "targets", RELEASE_TARGETS.join(",")).split(",")
  const signatures = Object.fromEntries(
    targets.flatMap((target) =>
      updaterArtifacts(config.productName, config.version, target).flatMap(
        ({ key, published }) => {
          const name = `${published}.sig`
          let text
          try {
            text = readFileSync(resolve(directory, name), "utf8")
          } catch {
            return []
          }
          if (!existsSync(resolve(directory, published)))
            throw new Error(
              `${published} is not in the release assets, but ${name} is. ` +
                `Publishing this manifest would offer an update that cannot be downloaded.`,
            )
          return [[key, signatureBlock(text, name)]]
        },
      ),
    ),
  )
  const body = releaseUpdaterManifest({
    productName: config.productName,
    version: config.version,
    tag,
    repository,
    targets,
    signatures,
    notes: option(args, "notes", ""),
    published: new Date().toISOString(),
  })
  const written = resolve(directory, "latest.json")
  writeFileSync(written, `${JSON.stringify(body, null, 2)}\n`)
  console.error(`  wrote ${written} for ${Object.keys(body.platforms).join(", ")}`)
}
