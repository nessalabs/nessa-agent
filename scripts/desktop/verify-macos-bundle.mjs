import { execFileSync, spawnSync } from "node:child_process"
import { existsSync, readFileSync } from "node:fs"
import { resolve } from "node:path"
import { pathToFileURL } from "node:url"
import { bundleArchitecture, includesBundle } from "./bundle-architecture.mjs"
import { verifyRuntimeFingerprint } from "./runtime-fingerprint.mjs"
import { runtimeExecutables, verifyRuntimeLayout } from "./runtime-layout.mjs"
import { verifyTerminalAutomation } from "./terminal-automation.mjs"
import { signingIdentity, signingProblems } from "./runtime-signing.mjs"
import { MESSAGES_BUNDLE, MESSAGES_EXECUTABLE } from "./messages-bundle.mjs"
import { PANEL_BUNDLE, PANEL_EXECUTABLE } from "./panel-bundle.mjs"

export function verifyMacosBundle({
  app,
  release,
  config,
  environment = process.env,
  arch = process.arch,
  run = execFileSync,
  runCapture = spawnSync,
}) {
  if (!existsSync(app)) throw new Error(`macOS application bundle is absent: ${app}`)

  const runtime = resolve(app, "Contents/Resources/runtime")
  verifyRuntimeFingerprint(runtime)
  verifyRuntimeLayout(runtime, "darwin")
  if (!existsSync(resolve(app, "Contents/MacOS/nessa-app-host")))
    throw new Error(`${app} does not hold Contents/MacOS/nessa-app-host`)
  const panel = verifyPanelHelper(app)
  verifyMessagesHelper(app)

  run("codesign", ["--verify", "--deep", "--strict", "--verbose=2", app], {
    stdio: "inherit",
  })
  run(
    "codesign",
    ["--verify", "--strict", "--verbose=2", resolve(runtime, MESSAGES_BUNDLE)],
    { stdio: "inherit" },
  )
  verifyTerminalAutomation(app, run)
  verifyTerminalAutomation(panel, run)

  const signedForReal =
    Boolean(signingIdentity(environment.APPLE_SIGNING_IDENTITY)) ||
    Boolean(environment.APPLE_CERTIFICATE?.trim())

  const notarized = signedForReal && Boolean(environment.APPLE_API_KEY?.trim())

  if (signedForReal)
    run("spctl", ["--assess", "--type", "execute", "--verbose=2", app], {
      stdio: "inherit",
    })

  if (signedForReal) {
    const staged = [...Object.values(runtimeExecutables("darwin")), MESSAGES_BUNDLE]
    const problems = staged.flatMap((name) => {
      const shown = runCapture(
        "codesign",
        ["--display", "--verbose=2", resolve(runtime, name)],
        { encoding: "utf8" },
      )
      if (shown.status !== 0)
        throw new Error(
          `Could not read the signature of runtime/${name}:\n${shown.stderr}`,
        )
      return signingProblems(name, shown.stderr)
    })
    if (problems.length > 0)
      throw new Error(
        `The bundled runtime is not signed for distribution:\n- ${problems.join("\n- ")}`,
      )
  }

  if (notarized) {
    run("xcrun", ["stapler", "validate", app], { stdio: "inherit" })
    run("spctl", ["--assess", "--type", "install", "--verbose=2", app], {
      stdio: "inherit",
    })
  }

  const target = environment.NESSA_BUILD_TARGET
  if (includesBundle(environment.NESSA_BUILD_BUNDLES, config.bundle.targets, "dmg")) {
    const architecture = bundleArchitecture(target, arch)
    const dmg = resolve(
      release,
      `bundle/dmg/${config.productName}_${config.version}_${architecture}.dmg`,
    )
    if (!existsSync(dmg)) throw new Error(`macOS disk image is absent: ${dmg}`)
    run("hdiutil", ["verify", dmg], { stdio: "inherit" })
    if (signedForReal)
      run("codesign", ["--verify", "--strict", "--verbose=2", dmg], {
        stdio: "inherit",
      })
    if (notarized) run("xcrun", ["stapler", "validate", dmg], { stdio: "inherit" })
  }
}

export function verifyPanelHelper(app, read = (path) => readFileSync(path, "utf8")) {
  const helper = resolve(app, "Contents/Library/LoginItems", PANEL_BUNDLE)
  const executable = resolve(helper, "Contents/MacOS", PANEL_EXECUTABLE)
  if (!existsSync(executable))
    throw new Error(`${app} does not hold ${PANEL_BUNDLE} with its executable`)
  const plist = read(resolve(helper, "Contents/Info.plist"))
  if (!/<key>LSUIElement<\/key>\s*<true\/>/.test(plist))
    throw new Error(`${PANEL_BUNDLE} would show a Dock icon: LSUIElement is not true`)
  if (!plist.includes("<string>so.nessa.app.panel</string>"))
    throw new Error(`${PANEL_BUNDLE} does not carry its own bundle identifier`)
  return helper
}

export function verifyMessagesHelper(app) {
  const helper = resolve(app, "Contents/Resources/runtime", MESSAGES_BUNDLE, "Contents")
  if (!existsSync(resolve(helper, "MacOS", MESSAGES_EXECUTABLE)))
    throw new Error(`${app} does not hold ${MESSAGES_BUNDLE} with its executable`)
  const plist = readFileSync(resolve(helper, "Info.plist"), "utf8")
  if (!plist.includes("<string>so.nessa.app.messages</string>"))
    throw new Error(`${MESSAGES_BUNDLE} does not carry its own bundle identifier`)
}

function main() {
  const root = resolve(import.meta.dirname, "../..")
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], {
      cwd: root,
      encoding: "utf8",
    }),
  )
  const target = process.env.NESSA_BUILD_TARGET
  const release = target
    ? resolve(metadata.target_directory, target, "release")
    : resolve(metadata.target_directory, "release")
  const app = resolve(release, "bundle/macos/Nessa.app")
  const config = JSON.parse(readFileSync(resolve(root, "src-tauri/tauri.conf.json")))
  verifyMacosBundle({ app, release, config })
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main()
