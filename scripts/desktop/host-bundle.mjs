import { execFileSync, spawn } from "node:child_process"
import { createHash } from "node:crypto"
import {
  createReadStream,
  createWriteStream,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { basename, join, resolve } from "node:path"
import { pipeline } from "node:stream/promises"
import { pathToFileURL } from "node:url"
import { constants, createZstdCompress, createZstdDecompress } from "node:zlib"

import { option } from "./cli.mjs"
import {
  compareVersions,
  elfRequirements,
  isElf,
  newestRequired,
} from "./elf-requirements.mjs"
import { verifyMinisign } from "./minisign.mjs"
import {
  HOST_BUNDLE_TARGETS,
  HOST_MANIFEST,
  hostBundleName,
  hostTarget,
} from "./release-assets.mjs"
import { verifyRuntimeFingerprint } from "./runtime-fingerprint.mjs"
import { runtimeExecutables } from "./runtime-layout.mjs"

export const HOST_MANIFEST_SCHEMA = 1

const NATIVE_HOST_TARGETS = {
  x64: "x86_64-unknown-linux-gnu",
  arm64: "aarch64-unknown-linux-gnu",
}

export function hostTargetOf(arch) {
  if (!Object.hasOwn(NATIVE_HOST_TARGETS, arch))
    throw new Error(`No host bundle is built on ${arch}`)
  return NATIVE_HOST_TARGETS[arch]
}

export const GLIBC_LIBRARIES = new Set([
  "ld-linux-x86-64.so.2",
  "ld-linux-aarch64.so.1",
  "libc.so.6",
  "libdl.so.2",
  "libm.so.6",
  "libpthread.so.0",
  "librt.so.1",
  "libutil.so.1",
  "libresolv.so.2",
])

export const COMPILER_RUNTIMES = new Set([
  "libgcc_s.so.1",
  "libstdc++.so.6",
  "libatomic.so.1",
])

const COMPRESSION_CHUNK_BYTES = 1 << 20

export const CXX_FLOORS = { GLIBCXX: "3.4.25", CXXABI: "1.3.11" }

function regularFiles(directory) {
  const files = []
  const visit = (path) => {
    const stat = lstatSync(path)
    if (stat.isDirectory())
      for (const child of readdirSync(path).sort()) visit(join(path, child))
    else if (stat.isFile()) files.push(path)
  }
  visit(directory)
  return files
}

function checkElf(found, name, machine) {
  if (found.machine !== machine)
    throw new Error(`${name} is built for ${found.machine}, not ${machine}`)
  for (const library of found.needed)
    if (!GLIBC_LIBRARIES.has(library) && !COMPILER_RUNTIMES.has(library))
      throw new Error(
        `${name} loads ${library} from the host. A host bundle may only use ` +
          `glibc and the compiler runtimes; link it statically or vendor it.`,
      )
}

function checkFloors(requirements, floor) {
  const glibc = newestRequired(requirements, "GLIBC")
  if (!glibc) throw new Error("No file in the runtime names a glibc version")
  if (compareVersions(glibc, floor) > 0)
    throw new Error(
      `The runtime needs glibc ${glibc}, newer than the ${floor} it promises. ` +
        `Build it in the glibc ${floor} container.`,
    )
  for (const [family, ceiling] of Object.entries(CXX_FLOORS)) {
    const newest = newestRequired(requirements, family)
    if (newest && compareVersions(newest, ceiling) > 0)
      throw new Error(
        `The runtime needs ${family}_${newest}, newer than ${family}_${ceiling}, ` +
          `which glibc ${floor} systems ship.`,
      )
  }
  return glibc
}

export function inspectHostRuntime(directory, target) {
  const { machine, glibc: floor } = hostTarget(target)
  verifyRuntimeFingerprint(directory)
  const runtimeManifest = JSON.parse(
    readFileSync(join(directory, "manifest.json"), "utf8"),
  )
  if (runtimeManifest.target !== target)
    throw new Error(
      `The runtime was prepared for ${runtimeManifest.target}, not ${target}`,
    )
  for (const name of Object.values(runtimeExecutables("linux")))
    if (!lstatSync(join(directory, name), { throwIfNoEntry: false })?.isFile())
      throw new Error(`The runtime has no ${name}`)
  const requirements = []
  for (const file of regularFiles(directory)) {
    if (!isElf(file)) continue
    const found = elfRequirements(file)
    checkElf(found, file.slice(directory.length + 1), machine)
    requirements.push(found)
  }
  if (requirements.length === 0) throw new Error("The runtime holds no ELF executables")
  const libraries = [
    ...new Set(
      requirements.flatMap(({ needed }) =>
        needed.filter((library) => COMPILER_RUNTIMES.has(library)),
      ),
    ),
  ].sort()
  return {
    glibc: checkFloors(requirements, floor),
    libraries,
    elfFiles: requirements.length,
  }
}

function run(command, args, { stdout = false } = {}) {
  const child = spawn(command, args, {
    stdio: ["ignore", stdout ? "pipe" : "ignore", "inherit"],
  })
  const exited = new Promise((resolveExit, rejectExit) => {
    child.on("error", rejectExit)
    child.on("close", (code, signal) =>
      code === 0
        ? resolveExit()
        : rejectExit(new Error(`${command} ${args[0]} exited with ${signal ?? code}`)),
    )
  })
  return { child, exited }
}

export const BUNDLE_VERSION_FILE = "version.txt"

export async function packArchive({ directory, archive, mtime, version }) {
  const tarPath = `${archive}.tar.partial`
  const temporary = `${archive}.partial`
  const stamp = mkdtempSync(join(tmpdir(), "nessa-host-version-"))
  try {
    writeFileSync(join(stamp, BUNDLE_VERSION_FILE), `${version}\n`)
    const tar = run("tar", [
      "--create",
      `--file=${tarPath}`,
      "--format=posix",
      "--pax-option=exthdr.name=%d/PaxHeaders/%f,delete=atime,delete=ctime",
      "--sort=name",
      `--mtime=@${mtime}`,
      "--owner=0",
      "--group=0",
      "--numeric-owner",
      "--mode=go-w",
      `--directory=${directory}`,
      ".",
      `--directory=${stamp}`,
      `./${BUNDLE_VERSION_FILE}`,
    ])
    await tar.exited
    await pipeline(
      createReadStream(tarPath, { highWaterMark: COMPRESSION_CHUNK_BYTES }),
      createZstdCompress({
        chunkSize: COMPRESSION_CHUNK_BYTES,
        params: { [constants.ZSTD_c_compressionLevel]: 19 },
      }),
      createWriteStream(temporary),
    )
    renameSync(temporary, archive)
  } finally {
    rmSync(tarPath, { force: true })
    rmSync(temporary, { force: true })
    rmSync(stamp, { recursive: true, force: true })
  }
}

async function archiveMembers(tarPath) {
  const tar = run("tar", ["--list", `--file=${tarPath}`], { stdout: true })
  const chunks = []
  tar.child.stdout.on("data", (chunk) => chunks.push(chunk))
  await tar.exited
  return Buffer.concat(chunks).toString("utf8").split("\n").filter(Boolean)
}

export function memberStaysInRoot(member) {
  const parts = member.replace(/\/$/, "").split("/")
  return parts[0] === "." && parts.slice(1).every((part) => part !== ".." && part !== "")
}

export async function unpackArchive(archive, into) {
  const tarPath = join(into, "..", `${basename(into)}.tar`)
  try {
    await pipeline(
      createReadStream(archive),
      createZstdDecompress(),
      createWriteStream(tarPath),
    )
    for (const member of await archiveMembers(tarPath))
      if (!memberStaysInRoot(member))
        throw new Error(`${archive} has a member outside its root: ${member}`)
    await run("tar", [
      "--extract",
      `--file=${tarPath}`,
      "--no-same-owner",
      `--directory=${into}`,
    ]).exited
    return into
  } finally {
    rmSync(tarPath, { force: true })
  }
}

async function sha256File(path) {
  const hash = createHash("sha256")
  await pipeline(createReadStream(path), hash)
  return hash.digest("hex")
}

export async function pack({ runtime, target, version, into, mtime }) {
  const { glibc, elfFiles } = inspectHostRuntime(runtime, target)
  mkdirSync(into, { recursive: true })
  const archive = join(into, hostBundleName(version, target))
  await packArchive({ directory: runtime, archive, mtime, version })
  return { archive, glibc, elfFiles }
}

export function takeBundleVersion(unpacked, version) {
  const path = join(unpacked, BUNDLE_VERSION_FILE)
  if (!lstatSync(path, { throwIfNoEntry: false })?.isFile())
    throw new Error(`The bundle has no ${BUNDLE_VERSION_FILE} at its root`)
  const found = readFileSync(path, "utf8").trim()
  if (found !== version)
    throw new Error(`The bundle's ${BUNDLE_VERSION_FILE} says ${found}, not ${version}`)
  rmSync(path)
}

export async function describeArchive(archive, target, version) {
  const unpacked = mkdtempSync(join(tmpdir(), "nessa-host-bundle-"))
  try {
    await unpackArchive(archive, unpacked)
    takeBundleVersion(unpacked, version)
    const { glibc, libraries } = inspectHostRuntime(unpacked, target)
    return {
      sha256: await sha256File(archive),
      size: lstatSync(archive).size,
      glibc,
      libraries,
    }
  } finally {
    rmSync(unpacked, { recursive: true, force: true })
  }
}

export async function writeHostManifest({
  directory,
  version,
  targets = HOST_BUNDLE_TARGETS,
}) {
  const bundles = {}
  for (const target of targets) {
    const file = hostBundleName(version, target)
    const archive = join(directory, file)
    if (!lstatSync(archive, { throwIfNoEntry: false })?.isFile())
      throw new Error(`${file} is not in ${directory}: every host target must be built`)
    bundles[hostTarget(target).key] = {
      file,
      ...(await describeArchive(archive, target, version)),
    }
  }
  const manifest = { schema: HOST_MANIFEST_SCHEMA, version, bundles }
  writeFileSync(join(directory, HOST_MANIFEST), `${JSON.stringify(manifest, null, 2)}\n`)
  return manifest
}

function readSignedManifest(directory, publicKeyText) {
  const path = join(directory, HOST_MANIFEST)
  const data = readFileSync(path)
  let signatureText
  try {
    signatureText = readFileSync(`${path}.sig`, "utf8")
  } catch {
    throw new Error(`${HOST_MANIFEST}.sig is missing: nothing signed the host manifest`)
  }
  try {
    verifyMinisign({ data, signatureText, publicKeyText })
  } catch (failure) {
    throw new Error(`${HOST_MANIFEST}.sig: ${failure.message}`, { cause: failure })
  }
  return JSON.parse(data.toString("utf8"))
}

export function checkManifestShape(manifest, version, targets = HOST_BUNDLE_TARGETS) {
  if (manifest.schema !== HOST_MANIFEST_SCHEMA)
    throw new Error(
      `${HOST_MANIFEST} is schema ${manifest.schema}, not ${HOST_MANIFEST_SCHEMA}`,
    )
  if (manifest.version !== version)
    throw new Error(`${HOST_MANIFEST} is for ${manifest.version}, not ${version}`)
  const keys = targets.map((target) => hostTarget(target).key)
  const extra = Object.keys(manifest.bundles ?? {}).filter((key) => !keys.includes(key))
  if (extra.length > 0)
    throw new Error(`${HOST_MANIFEST} names unknown bundles: ${extra.join(", ")}`)
  return targets.map((target) => {
    const { key, glibc: floor } = hostTarget(target)
    const bundle = manifest.bundles?.[key]
    if (!bundle) throw new Error(`${HOST_MANIFEST} has no ${key} bundle`)
    const expected = hostBundleName(version, target)
    if (bundle.file !== expected)
      throw new Error(`${HOST_MANIFEST} names ${bundle.file} for ${key}, not ${expected}`)
    if (!/^[0-9a-f]{64}$/.test(bundle.sha256 ?? ""))
      throw new Error(`${HOST_MANIFEST} gives ${key} no sha256`)
    if (!Number.isSafeInteger(bundle.size) || bundle.size <= 0)
      throw new Error(`${HOST_MANIFEST} gives ${key} no size`)
    if (typeof bundle.glibc !== "string" || compareVersions(bundle.glibc, floor) > 0)
      throw new Error(
        `${HOST_MANIFEST} gives ${key} glibc ${bundle.glibc}, above ${floor}`,
      )
    if (
      !Array.isArray(bundle.libraries) ||
      !bundle.libraries.every((library) => COMPILER_RUNTIMES.has(library))
    )
      throw new Error(
        `${HOST_MANIFEST} gives ${key} libraries outside the compiler runtimes`,
      )
    return bundle
  })
}

export async function verifyHostRelease({
  directory,
  version,
  publicKeyText,
  targets = HOST_BUNDLE_TARGETS,
}) {
  const manifest = readSignedManifest(directory, publicKeyText)
  for (const bundle of checkManifestShape(manifest, version, targets)) {
    const archive = join(directory, bundle.file)
    const size = lstatSync(archive, { throwIfNoEntry: false })?.size
    if (size === undefined) throw new Error(`${bundle.file} is not in ${directory}`)
    if (size !== bundle.size)
      throw new Error(
        `${bundle.file} is ${size} bytes; ${HOST_MANIFEST} says ${bundle.size}`,
      )
    const sha256 = await sha256File(archive)
    if (sha256 !== bundle.sha256)
      throw new Error(
        `${bundle.file} has sha256 ${sha256}; ${HOST_MANIFEST} says ${bundle.sha256}`,
      )
  }
  return manifest
}

async function main() {
  const root = resolve(import.meta.dirname, "../..")
  const args = process.argv.slice(2)
  const [command] = args
  const config = JSON.parse(
    readFileSync(resolve(root, "src-tauri/tauri.conf.json"), "utf8"),
  )
  const version = option(args, "version", config.version)
  const directory = resolve(root, option(args, "directory", "release-staging"))
  if (command === "pack") {
    const mtime = option(
      args,
      "mtime",
      execFileSync("git", ["log", "-1", "--format=%ct"], {
        cwd: root,
        encoding: "utf8",
      }).trim(),
    )
    const { archive, glibc, elfFiles } = await pack({
      runtime: resolve(root, option(args, "runtime", "src-tauri/runtime")),
      target: option(args, "target", hostTargetOf(process.arch)),
      version,
      into: directory,
      mtime,
    })
    console.error(`  packed ${archive} (${elfFiles} ELF files, needs glibc ${glibc})`)
  } else if (command === "manifest") {
    const manifest = await writeHostManifest({ directory, version })
    console.log(JSON.stringify(manifest, null, 2))
  } else if (command === "verify") {
    const keyFile = option(args, "public-key-file", undefined)
    const publicKeyText = keyFile
      ? readFileSync(resolve(keyFile), "utf8")
      : config.plugins.updater.pubkey
    await verifyHostRelease({ directory, version, publicKeyText })
    console.error(`  ${HOST_MANIFEST} in ${directory} verifies for ${version}`)
  } else {
    console.error(
      "Usage: host-bundle.mjs pack|manifest|verify [--directory DIR] [options]",
    )
    process.exit(2)
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href)
  await main().catch((failure) => {
    console.error(failure.message)
    process.exit(1)
  })
