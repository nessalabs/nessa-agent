import { execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import {
  copyFileSync,
  createReadStream,
  existsSync,
  lstatSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs"
import { basename, resolve } from "node:path"
import { pipeline } from "node:stream/promises"
import { pathToFileURL } from "node:url"
import {
  bundleArchitecture,
  linuxBundleArchitecture,
  linuxBundles,
} from "./bundle-architecture.mjs"
import { option } from "./cli.mjs"
import { verifyMinisign } from "./minisign.mjs"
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

function releaseAssetInventory(productName, version, target) {
  const updates = updaterArtifacts(productName, version, target).map(
    ({ built, published }) => ({ built, published, updater: true }),
  )
  if (targetPlatform(target).platform !== "darwin") return updates
  const image = diskImageAssetName(productName, version, target)
  return [
    ...updates,
    {
      built: `${bundleDirectory(target)}/dmg/${image}`,
      published: image,
      updater: false,
    },
  ]
}

export function unsignedStagedAssets(productName, version, target) {
  return releaseAssetInventory(productName, version, target).map(
    ({ built, published }) => ({ built, published }),
  )
}

export function stagedAssets(productName, version, target) {
  return releaseAssetInventory(productName, version, target).flatMap(
    ({ built, published, updater }) =>
      updater
        ? [
            { built, published },
            { built: `${built}.sig`, published: `${published}.sig` },
          ]
        : [{ built, published }],
  )
}

export const CHECKSUMS_SCHEMA = 1

export function checksumsManifestName(target) {
  return `checksums-${releaseTarget(target)}.json`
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

export async function sha256File(filePath) {
  const hash = createHash("sha256")
  await pipeline(createReadStream(filePath), hash)
  return hash.digest("hex")
}

function assertExactDirectoryFiles(directory, expectedNames, label) {
  const expected = [...new Set(expectedNames)].sort()
  const expectedSet = new Set(expected)
  const actual = readdirSync(directory).sort()
  const actualSet = new Set(actual)
  const missing = expected.filter((name) => !actualSet.has(name))
  if (missing.length > 0)
    throw new Error(`${label} is missing expected files: ${missing.join(", ")}`)
  const unexpected = actual.filter((name) => !expectedSet.has(name))
  if (unexpected.length > 0)
    throw new Error(`${label} contains unexpected files: ${unexpected.join(", ")}`)
  for (const name of expected) {
    if (!lstatSync(resolve(directory, name)).isFile())
      throw new Error(`${label} entry ${name} is not a regular file`)
  }
}

export async function stageUnsignedAssets({ root, target, into, productName, version }) {
  mkdirSync(into, { recursive: true })
  const existing = readdirSync(into)
  if (existing.length > 0)
    throw new Error(
      `Staging directory ${into} must be empty before staging, found: ${existing.join(", ")}`,
    )
  const assets = unsignedStagedAssets(productName, version, target)
  const files = {}
  for (const asset of assets) {
    const source = resolve(root, asset.built)
    if (!existsSync(source) || !lstatSync(source).isFile())
      throw new Error(
        `The build produced no ${asset.built}.\n` +
          `A missing archive or disk image means the macOS row's bundles did not ask\n` +
          `for it, and a missing .deb means the Linux build made none.`,
      )
    const destination = resolve(into, asset.published)
    copyFileSync(source, destination)
    files[asset.published] = {
      size: lstatSync(destination).size,
      sha256: await sha256File(destination),
    }
    console.error(`  ${asset.built} -> ${asset.published}`)
  }
  const manifestName = checksumsManifestName(target)
  const manifest = {
    schema: CHECKSUMS_SCHEMA,
    productName,
    version,
    target,
    files,
  }
  writeFileSync(resolve(into, manifestName), `${JSON.stringify(manifest, null, 2)}\n`)
  assertExactDirectoryFiles(
    into,
    [...assets.map((asset) => asset.published), manifestName],
    `staged unsigned release (${target})`,
  )
  return manifest
}

export async function verifyUnsignedRelease({
  directory,
  productName,
  version,
  targets = RELEASE_TARGETS,
}) {
  const expectedFiles = targets.flatMap((target) => [
    ...unsignedStagedAssets(productName, version, target).map((asset) => asset.published),
    checksumsManifestName(target),
  ])
  assertExactDirectoryFiles(directory, expectedFiles, "unsigned release")
  const verified = {}
  for (const target of targets) {
    const manifestName = checksumsManifestName(target)
    const manifestPath = resolve(directory, manifestName)
    let manifest
    try {
      manifest = JSON.parse(readFileSync(manifestPath, "utf8"))
    } catch (failure) {
      throw new Error(`${manifestName} is not valid JSON`, { cause: failure })
    }
    if (manifest.schema !== CHECKSUMS_SCHEMA)
      throw new Error(
        `${manifestName} has schema ${manifest.schema}, expected ${CHECKSUMS_SCHEMA}`,
      )
    if (manifest.productName !== productName)
      throw new Error(
        `${manifestName} is for product ${manifest.productName}, expected ${productName}`,
      )
    if (manifest.version !== version)
      throw new Error(
        `${manifestName} is for version ${manifest.version}, expected ${version}`,
      )
    if (manifest.target !== target)
      throw new Error(
        `${manifestName} is for target ${manifest.target}, expected ${target}`,
      )
    const expectedTargetAssets = unsignedStagedAssets(productName, version, target)
      .map((asset) => asset.published)
      .sort()
    const declaredFiles =
      manifest.files &&
      typeof manifest.files === "object" &&
      !Array.isArray(manifest.files)
        ? manifest.files
        : null
    if (!declaredFiles) throw new Error(`${manifestName} has no files map`)
    const declaredNames = Object.keys(declaredFiles).sort()
    if (
      declaredNames.length !== expectedTargetAssets.length ||
      declaredNames.some((name, index) => name !== expectedTargetAssets[index])
    )
      throw new Error(
        `${manifestName} lists [${declaredNames.join(", ")}], expected [${expectedTargetAssets.join(", ")}]`,
      )
    for (const name of expectedTargetAssets) {
      const entry = Object.hasOwn(declaredFiles, name) ? declaredFiles[name] : undefined
      if (!Number.isSafeInteger(entry?.size) || entry.size <= 0)
        throw new Error(`${manifestName} gives ${name} an invalid size`)
      if (typeof entry?.sha256 !== "string" || !/^[0-9a-f]{64}$/.test(entry.sha256))
        throw new Error(`${manifestName} gives ${name} an invalid sha256`)
      const filePath = resolve(directory, name)
      const actualSize = lstatSync(filePath).size
      if (actualSize !== entry.size)
        throw new Error(
          `${name} is ${actualSize} bytes; ${manifestName} says ${entry.size}`,
        )
      const actualSha256 = await sha256File(filePath)
      if (actualSha256 !== entry.sha256)
        throw new Error(
          `${name} has sha256 ${actualSha256}; ${manifestName} says ${entry.sha256}`,
        )
    }
    verified[target] = manifest
  }
  return verified
}

function defaultSignFile(filePath) {
  const pnpm = process.platform === "win32" ? "pnpm.cmd" : "pnpm"
  execFileSync(pnpm, ["exec", "tauri", "signer", "sign", filePath], {
    stdio: "inherit",
  })
}

export async function signReleaseAssets({
  directory,
  into,
  productName,
  version,
  publicKeyText,
  targets = RELEASE_TARGETS,
  signFile = defaultSignFile,
}) {
  await verifyUnsignedRelease({ directory, productName, version, targets })
  mkdirSync(into, { recursive: true })
  const existing = readdirSync(into)
  if (existing.length > 0)
    throw new Error(
      `Signing output directory ${into} must be empty, found: ${existing.join(", ")}`,
    )
  for (const target of targets) {
    for (const asset of unsignedStagedAssets(productName, version, target)) {
      copyFileSync(resolve(directory, asset.published), resolve(into, asset.published))
    }
  }
  const signed = []
  for (const target of targets) {
    for (const { published } of updaterArtifacts(productName, version, target)) {
      const assetPath = resolve(into, published)
      signFile(assetPath)
      const sigName = `${published}.sig`
      const sigPath = `${assetPath}.sig`
      if (!existsSync(sigPath) || !lstatSync(sigPath).isFile())
        throw new Error(`Signing ${published} did not produce ${sigName}`)
      const sigText = readFileSync(sigPath, "utf8")
      const block = signatureBlock(sigText, sigName)
      try {
        verifyMinisign({
          data: readFileSync(assetPath),
          signatureText: block,
          publicKeyText,
        })
      } catch (failure) {
        throw new Error(`${sigName}: ${failure.message}`, { cause: failure })
      }
      signed.push(published)
      console.error(`  signed and verified ${published}`)
    }
  }
  assertExactDirectoryFiles(
    into,
    targets.flatMap((target) =>
      stagedAssets(productName, version, target).map((asset) => asset.published),
    ),
    "signed release",
  )
  return signed
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href)
  await main().catch((failure) => {
    console.error(failure.message)
    process.exit(1)
  })

async function main() {
  const root = resolve(import.meta.dirname, "../..")
  const args = process.argv.slice(2)
  const [command] = args
  const config = JSON.parse(
    readFileSync(resolve(root, "src-tauri/tauri.conf.json"), "utf8"),
  )
  if (
    command !== "stage" &&
    command !== "verify-unsigned" &&
    command !== "sign" &&
    command !== "manifest"
  ) {
    console.error(
      `Usage: release-assets.mjs stage|verify-unsigned|sign|manifest [options]`,
    )
    process.exit(2)
  }
  if (command === "stage") await stage(root, args, config)
  else if (command === "verify-unsigned") await verifyUnsigned(root, args, config)
  else if (command === "sign") await sign(root, args, config)
  else manifest(root, args, config)
}

async function stage(root, args, config) {
  const target = option(args, "target", undefined)
  if (!target) throw new Error("--target is required")
  const into = resolve(root, option(args, "into", "release-staging"))
  await stageUnsignedAssets({
    root,
    target,
    into,
    productName: config.productName,
    version: config.version,
  })
}

async function verifyUnsigned(root, args, config) {
  const directory = resolve(root, option(args, "directory", "unsigned-assets"))
  const targets = option(args, "targets", RELEASE_TARGETS.join(",")).split(",")
  await verifyUnsignedRelease({
    directory,
    productName: config.productName,
    version: config.version,
    targets,
  })
  console.error(`  verified unsigned release assets in ${directory}`)
}

async function sign(root, args, config) {
  const directory = resolve(root, option(args, "directory", "unsigned-assets"))
  const into = resolve(root, option(args, "into", "signed-assets"))
  const targets = option(args, "targets", RELEASE_TARGETS.join(",")).split(",")
  const keyFile = option(args, "public-key-file", undefined)
  const publicKeyText = keyFile
    ? readFileSync(resolve(keyFile), "utf8")
    : config.plugins.updater.pubkey
  await signReleaseAssets({
    directory,
    into,
    productName: config.productName,
    version: config.version,
    publicKeyText,
    targets,
  })
}

function manifest(root, args, config) {
  const directory = resolve(root, option(args, "directory", "release-assets"))
  const tag = option(args, "tag", process.env.GITHUB_REF_NAME)
  const repository = option(args, "repository", process.env.GITHUB_REPOSITORY)
  if (!tag) throw new Error("--tag is required")
  if (!repository) throw new Error("--repository is required")
  const targets = option(args, "targets", RELEASE_TARGETS.join(",")).split(",")
  const keyFile = option(args, "public-key-file", undefined)
  const publicKeyText = keyFile
    ? readFileSync(resolve(keyFile), "utf8")
    : config.plugins.updater.pubkey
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
          const assetPath = resolve(directory, published)
          if (!existsSync(assetPath))
            throw new Error(
              `${published} is not in the release assets, but ${name} is. ` +
                `Publishing this manifest would offer an update that cannot be downloaded.`,
            )
          const block = signatureBlock(text, name)
          try {
            verifyMinisign({
              data: readFileSync(assetPath),
              signatureText: block,
              publicKeyText,
            })
          } catch (failure) {
            throw new Error(`${name}: ${failure.message}`, { cause: failure })
          }
          return [[key, block]]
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
