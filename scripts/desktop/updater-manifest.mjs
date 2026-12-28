import { linuxBundles } from "./bundle-architecture.mjs"

export function updaterTarget(platform, arch) {
  const os = { darwin: "darwin", linux: "linux", win32: "windows" }[platform]
  const cpu = {
    x64: "x86_64",
    arm64: "aarch64",
    ia32: "i686",
    arm: "armv7",
    riscv64: "riscv64",
  }[arch]
  if (!os) throw new Error(`No updater target for platform ${platform}`)
  if (!cpu) throw new Error(`No updater target for architecture ${arch}`)
  return `${os}-${cpu}`
}

export function releaseManifest({ version, notes, platforms, published }) {
  const targets = Object.keys(platforms)
  if (targets.length === 0)
    throw new Error("A release manifest with no platforms applies to nothing")
  for (const target of targets) {
    const { signature, url } = platforms[target]
    if (!signature) throw new Error(`No signature for ${target}`)
    if (!url) throw new Error(`No artifact URL for ${target}`)
  }
  return {
    version,
    notes,
    pub_date: published,
    platforms: Object.fromEntries(
      targets.map((target) => [
        target,
        { signature: platforms[target].signature, url: platforms[target].url },
      ]),
    ),
  }
}

export const CHECK_ONLY_SIGNATURE = Buffer.from(
  "check-only harness: not a signature, and never verified",
).toString("base64")

export function defaultArtifacts(platform, version, targetDirectory = "target") {
  const artifacts = {
    darwin: ["macos/Nessa.app.tar.gz"],
    linux: [linuxBundles("Nessa", version, "amd64").deb],
    win32: [`nsis/Nessa_${version}_x64-setup.exe`],
  }[platform]
  if (!artifacts)
    throw new Error(`No updater artifact is bundled for platform ${platform}`)
  return artifacts.map((artifact) => `${targetDirectory}/release/bundle/${artifact}`)
}
