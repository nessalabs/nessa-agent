import { existsSync } from "node:fs"

import { resolve } from "node:path"

import { includesBundle } from "./bundle-architecture.mjs"
import { PANEL_BUNDLE_FILE, stagedPanelBundle } from "./panel-bundle.mjs"
import { LINUX_RUNTIME_TARGET } from "./prepare-linux.mjs"
import { HOST_MANIFEST, releaseBundles } from "./release-assets.mjs"
import { desktopStageEnvironment, resolveDesktopStage } from "./stage.mjs"

function optionValue(args, longName, shortName) {
  const matches = []
  for (let index = 0; index < args.length; index += 1) {
    const argument = args[index]
    if (argument === longName || argument === shortName) {
      const value = args[index + 1]
      if (!value || value.startsWith("-")) throw new Error(`${longName} requires a value`)
      matches.push(value)
      index += 1
    } else if (argument.startsWith(`${longName}=`)) {
      const value = argument.slice(longName.length + 1)
      if (!value) throw new Error(`${longName} requires a value`)
      matches.push(value)
    } else if (shortName && argument.startsWith(`${shortName}=`)) {
      const value = argument.slice(shortName.length + 1)
      if (!value) throw new Error(`${longName} requires a value`)
      matches.push(value)
    } else if (
      shortName &&
      argument.startsWith(shortName) &&
      argument.length > shortName.length
    ) {
      matches.push(argument.slice(shortName.length))
    }
  }
  if (matches.length > 1) throw new Error(`${longName} may be specified only once`)
  return matches[0]
}

function withoutOption(args, longName) {
  const forwarded = []
  for (let index = 0; index < args.length; index += 1) {
    const argument = args[index]
    if (argument === longName) {
      index += 1
    } else if (!argument.startsWith(`${longName}=`)) {
      forwarded.push(argument)
    }
  }
  return forwarded
}

const BUNDLE_VERIFIERS = {
  darwin: "scripts/desktop/verify-macos-bundle.mjs",
  linux: "scripts/desktop/verify-linux-bundle.mjs",
}

export function choosesBundles(args) {
  return args.some(
    (argument) =>
      argument === "--no-bundle" ||
      argument === "--bundles" ||
      argument.startsWith("--bundles=") ||
      /^-[^-]*b/.test(argument),
  )
}

export function splitRunnerArguments(args) {
  const start = args.indexOf("--")
  return start === -1
    ? { own: args, runner: [] }
    : { own: args.slice(0, start), runner: args.slice(start) }
}

export function parseBuildArguments(args) {
  return {
    stage: optionValue(args, "--stage"),
    target: optionValue(args, "--target", "-t"),
    bundles: optionValue(args, "--bundles", "-b"),
    release: args.includes("--release") || args.includes("-r"),
  }
}

export const HOST_BUNDLES = "src-tauri/host-bundles"

export function bundleResources({ environment, present }) {
  const manifest = `${HOST_BUNDLES}/${HOST_MANIFEST}`
  const carried = present(manifest) && present(`${manifest}.sig`)
  if (!carried && environment.NESSA_REQUIRE_HOST_BUNDLES === "1")
    throw new Error(
      `This build must carry the Linux host bundles: ${manifest} and its .sig are not there`,
    )
  return carried
    ? { "runtime/": "runtime/", "host-bundles/": "host-bundles/" }
    : { "runtime/": "runtime/" }
}

export function runDesktopBuild({
  args,
  environment,
  platform,
  spawn,
  now = Date.now,
  present = existsSync,
}) {
  const { own, runner: runnerArgs } = splitRunnerArguments(args)
  const parsed = parseBuildArguments(own)
  const { stage: requestedStage, target } = parsed
  if (platform === "linux" && choosesBundles(own))
    throw new Error(
      "A Linux build makes the release's bundles; drop --bundles and --no-bundle",
    )
  if (
    platform === "darwin" &&
    parsed.bundles &&
    !includesBundle(parsed.bundles, [], "app")
  )
    throw new Error(
      `A macOS build verifies the .app, which the bundler removes unless it is built too; use --bundles app,${parsed.bundles}`,
    )
  const bundles =
    parsed.bundles ??
    (platform === "linux" ? releaseBundles(target ?? LINUX_RUNTIME_TARGET) : undefined)
  const stage = resolveDesktopStage({
    environment,
    fallback: "prod",
    requested: requestedStage,
  })
  const buildEnvironment = desktopStageEnvironment(environment, stage)
  const tauriArgs = withoutOption(own, "--stage")
  if (bundles && !parsed.bundles) tauriArgs.push("--bundles", bundles)
  if (platform === "darwin" || platform === "linux") {
    const bundle = { resources: bundleResources({ environment, present }) }
    if (platform === "darwin") {
      const identity = environment.APPLE_SIGNING_IDENTITY?.trim() || "-"
      bundle.macOS = {
        signingIdentity: identity,
        files: {
          [PANEL_BUNDLE_FILE]: stagedPanelBundle(
            environment,
            resolve(import.meta.dirname, "../.."),
          ),
        },
      }
    }
    tauriArgs.push("--config", JSON.stringify({ bundle }))
  }
  const command = ["exec", "tauri", "build", ...tauriArgs, ...runnerArgs]

  const pnpm = platform === "win32" ? "pnpm.cmd" : "pnpm"
  const started = now()
  const build = spawn(pnpm, command, { env: buildEnvironment, stdio: "inherit" })
  if (build.error) throw build.error
  if (build.status !== 0) return build.status ?? 1
  if (!Object.hasOwn(BUNDLE_VERIFIERS, platform)) return 0

  const verificationEnvironment = { ...buildEnvironment }
  delete verificationEnvironment.NESSA_BUILD_TARGET
  delete verificationEnvironment.NESSA_BUILD_BUNDLES
  if (target) verificationEnvironment.NESSA_BUILD_TARGET = target
  if (bundles) verificationEnvironment.NESSA_BUILD_BUNDLES = bundles
  verificationEnvironment.NESSA_BUILD_STARTED = String(started)
  if (platform === "darwin") {
    const staple = spawn("node", ["scripts/desktop/notarize-disk-image.mjs"], {
      env: verificationEnvironment,
      stdio: "inherit",
    })
    if (staple.error) throw staple.error
    if (staple.status !== 0) return staple.status ?? 1
  }

  const verify = spawn("node", [BUNDLE_VERIFIERS[platform]], {
    env: verificationEnvironment,
    stdio: "inherit",
  })
  if (verify.error) throw verify.error
  return verify.status ?? 1
}
