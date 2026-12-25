import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { resolve } from "node:path"
import test from "node:test"
import { releaseBundles } from "./release-assets.mjs"
import {
  bundleArchitecture,
  includesBundle,
  linuxBundleArchitecture,
  linuxBundles,
} from "./bundle-architecture.mjs"
import {
  choosesBundles,
  HOST_BUNDLES,
  parseBuildArguments,
  runDesktopBuild,
} from "./build-command.mjs"

const config = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"))
const packageConfig = JSON.parse(readFileSync("package.json", "utf8"))

test("packaged desktop content policy permits required local capabilities", () => {
  const policy = config.app.security.csp
  assert.equal(typeof policy, "string")
  const directives = Object.fromEntries(
    policy.split(";").map((directive) => {
      const [name, ...values] = directive.trim().split(/\s+/)
      return [name, values]
    }),
  )
  assert.deepEqual(directives, {
    "default-src": ["'self'"],
    // Agent replies are parsed by Words (@pierre/words, through the kit's
    // ReplyMarkdown), which compiles WebAssembly when the window loads. A
    // policy without 'wasm-unsafe-eval' refuses that compile, and the
    // window's scripts fail to load at all. It allows compiling WebAssembly
    // only, not eval.
    "script-src": ["'self'", "'wasm-unsafe-eval'"],
    "style-src": ["'self'", "'unsafe-inline'"],
    "font-src": ["'self'", "data:"],
    "media-src": ["'self'", "data:"],
    "img-src": ["'self'", "asset:", "http://asset.localhost", "blob:", "data:", "https:"],
    "connect-src": [
      "'self'",
      // The window reads a pasted image's or attached file's bytes back from
      // its object URL to upload them (desktop/dependencies.ts, `imageBytes`).
      // 'self' does not match blob: URLs, so without it every attachment
      // fails as unreadable before anything reaches the gateway.
      "blob:",
      "ipc:",
      "http://ipc.localhost",
      // Every loopback port: the gateway's stage ports and the ports the app
      // holds for SSH hosts (src-tauri/src/ssh_hosts/), kept per host.
      "ws://127.0.0.1:*",
      "http://127.0.0.1:*",
      "https:",
    ],
    "object-src": ["'none'"],
    "base-uri": ["'self'"],
    // Only the MCP Apps sandbox proxy (src-tauri/src/app_sandbox.rs), as a
    // scheme where the platform gives it one and an http host on Windows.
    "frame-src": ["nessa-sandbox:", "http://nessa-sandbox.localhost"],
    "form-action": ["'none'"],
  })
  assert.equal(config.app.security.devCsp, null)
})

test("a packaged window keeps the inline styles its policy allows", () => {
  const { csp, dangerousDisableAssetCspModification } = config.app.security
  assert.match(csp, /style-src 'self' 'unsafe-inline'/)
  assert.deepEqual(dangerousDisableAssetCspModification, ["style-src"])
})

test("the updater checks published releases against a public key only", () => {
  const updater = config.plugins.updater
  assert.deepEqual(updater.endpoints, [
    "https://github.com/nessalabs/nessa-agent/releases/latest/download/latest.json",
  ])
  // Without this the bundler produces no update artifacts at all, and the
  // endpoint above would describe releases nothing can install.
  assert.equal(config.bundle.createUpdaterArtifacts, true)

  // The signing key's other half lives outside the repository. A secret key
  // pasted in here would verify signatures just as happily, so the guard is on
  // what the configured key actually says it is.
  const key = Buffer.from(updater.pubkey, "base64").toString("utf8")
  assert.match(key, /^untrusted comment: minisign public key: [0-9A-F]+\n/)
  assert.doesNotMatch(key, /secret key/i)
})

test("native bundle verification selects Intel, Apple Silicon, and universal images", () => {
  assert.equal(bundleArchitecture(undefined, "x64"), "x64")
  assert.equal(bundleArchitecture(undefined, "arm64"), "aarch64")
  assert.equal(bundleArchitecture("x86_64-apple-darwin", "arm64"), "x64")
  assert.equal(bundleArchitecture("aarch64-apple-darwin", "x64"), "aarch64")
  assert.equal(bundleArchitecture("universal-apple-darwin", "arm64"), "universal")
  assert.throws(() => bundleArchitecture(undefined, "ia32"), /Unsupported/)
  assert.throws(() => bundleArchitecture("powerpc-apple-darwin", "x64"), /Unsupported/)
})

test("Linux package verification reads the names the bundler writes", () => {
  assert.equal(linuxBundleArchitecture("x86_64-unknown-linux-gnu", "arm64"), "amd64")
  assert.equal(linuxBundleArchitecture(undefined, "x64"), "amd64")
  assert.throws(
    () => linuxBundleArchitecture("aarch64-unknown-linux-gnu", "x64"),
    /Unsupported/,
  )
  assert.throws(() => linuxBundleArchitecture(undefined, "arm64"), /Unsupported/)
  assert.deepEqual(linuxBundles("Nessa", "0.1.0", "amd64"), {
    deb: "deb/Nessa_0.1.0_amd64.deb",
  })
})

test("bundle verification follows explicit bundles or the authoritative default", () => {
  assert.equal(config.bundle.targets, "all")
  assert.equal(includesBundle(undefined, config.bundle.targets, "dmg"), true)
  assert.equal(includesBundle("app", config.bundle.targets, "dmg"), false)
  assert.equal(includesBundle("app,dmg", config.bundle.targets, "dmg"), true)
  assert.equal(includesBundle("all", ["app"], "dmg"), true)
})

test("the public desktop build command verifies the final bundle", () => {
  assert.equal(packageConfig.scripts["app:build"], "node scripts/desktop/build.mjs")
  assert.equal(packageConfig.scripts.app, "node scripts/desktop/dev.mjs")
  const buildScript = readFileSync("scripts/desktop/build.mjs", "utf8")
  assert.match(buildScript, /runDesktopBuild/)
  assert.match(buildScript, /if \(status !== 0\) process\.exit/)
})

test("generated runtime resources exist only in the public build configuration", () => {
  assert.match(readFileSync(".gitignore", "utf8"), /^src-tauri\/runtime\/$/m)
  assert.equal(config.bundle.resources, undefined)
  const calls = []
  runDesktopBuild({
    args: [],
    environment: {},
    platform: "darwin",
    spawn(command, args, options) {
      calls.push({ command, args, options })
      return { status: 0 }
    },
  })
  const configIndex = calls[0].args.indexOf("--config")
  assert.ok(configIndex >= 0)
  assert.deepEqual(JSON.parse(calls[0].args[configIndex + 1]), {
    bundle: {
      resources: { "runtime/": "runtime/" },
      macOS: {
        signingIdentity: "-",
        files: {
          "Library/LoginItems/Nessa Panel.app": resolve(
            "target/panel-bundle/Nessa Panel.app",
          ),
        },
      },
    },
  })

  const relocated = []
  runDesktopBuild({
    args: [],
    environment: { CARGO_TARGET_DIR: "/tmp/nessa-target" },
    platform: "darwin",
    spawn(command, args, options) {
      relocated.push({ command, args, options })
      return { status: 0 }
    },
  })
  const relocatedConfig = JSON.parse(
    relocated[0].args[relocated[0].args.indexOf("--config") + 1],
  )
  assert.deepEqual(relocatedConfig.bundle.macOS.files, {
    "Library/LoginItems/Nessa Panel.app": resolve(
      "/tmp/nessa-target/panel-bundle/Nessa Panel.app",
    ),
  })

  const linuxCalls = []
  runDesktopBuild({
    args: [],
    environment: {},
    platform: "linux",
    spawn(command, args, options) {
      linuxCalls.push({ command, args, options })
      return { status: 0 }
    },
  })
  const linuxConfig = linuxCalls[0].args.indexOf("--config")
  assert.deepEqual(JSON.parse(linuxCalls[0].args[linuxConfig + 1]), {
    bundle: { resources: { "runtime/": "runtime/" } },
  })

  const windowsCalls = []
  runDesktopBuild({
    args: [],
    environment: {},
    platform: "win32",
    spawn(command, args, options) {
      windowsCalls.push({ command, args, options })
      return { status: 0 }
    },
  })
  assert.equal(windowsCalls[0].args.includes("--config"), false)
})

test("the app carries the signed Linux host bundles when they were built", () => {
  assert.match(readFileSync(".gitignore", "utf8"), /^src-tauri\/host-bundles\/$/m)
  const built = (path) => path.startsWith(`${HOST_BUNDLES}/host-manifest.json`)
  const resources = (present, environment = {}) => {
    const calls = []
    runDesktopBuild({
      args: [],
      environment,
      platform: "darwin",
      present,
      spawn(command, args) {
        calls.push(args)
        return { status: 0 }
      },
    })
    return JSON.parse(calls[0][calls[0].indexOf("--config") + 1]).bundle.resources
  }
  assert.deepEqual(resources(built), {
    "runtime/": "runtime/",
    "host-bundles/": "host-bundles/",
  })
  assert.deepEqual(
    resources(() => false),
    { "runtime/": "runtime/" },
  )
  assert.deepEqual(
    resources((path) => path === `${HOST_BUNDLES}/host-manifest.json`),
    { "runtime/": "runtime/" },
  )
  let spawned = 0
  assert.throws(
    () =>
      runDesktopBuild({
        args: [],
        environment: { NESSA_REQUIRE_HOST_BUNDLES: "1" },
        platform: "darwin",
        present: () => false,
        spawn() {
          spawned += 1
          return { status: 0 }
        },
      }),
    /must carry the Linux host bundles/,
  )
  assert.equal(spawned, 0)
  assert.equal(
    resources(built, { NESSA_REQUIRE_HOST_BUNDLES: "1" })["host-bundles/"],
    "host-bundles/",
  )
})

test("build argument forms select the exact artifact and disk image to verify", () => {
  assert.deepEqual(
    parseBuildArguments([
      "--stage=dev",
      "--target=aarch64-apple-darwin",
      "--bundles=dmg,app",
    ]),
    { stage: "dev", target: "aarch64-apple-darwin", bundles: "dmg,app", release: false },
  )
  assert.deepEqual(parseBuildArguments(["-t", "x86_64-apple-darwin", "-b", "app,dmg"]), {
    stage: undefined,
    target: "x86_64-apple-darwin",
    bundles: "app,dmg",
    release: false,
  })
  assert.deepEqual(parseBuildArguments(["-tuniversal-apple-darwin", "-b=dmg"]), {
    stage: undefined,
    target: "universal-apple-darwin",
    bundles: "dmg",
    release: false,
  })
  assert.equal(parseBuildArguments(["--release"]).release, true)
  assert.equal(parseBuildArguments(["-r"]).release, true)
  for (const args of [
    ["--target"],
    ["--target="],
    ["-t="],
    ["--target", "one", "--target=two"],
    ["--bundles"],
    ["--bundles="],
    ["-b", "app", "--bundles=dmg"],
    ["--stage"],
    ["--stage="],
    ["--stage", "dev", "--stage=prod"],
  ]) {
    assert.throws(() => parseBuildArguments(args))
  }
})

test("equal-form build arguments reach final verification unchanged", () => {
  const calls = []
  const status = runDesktopBuild({
    args: ["--stage=dev", "--target=aarch64-apple-darwin", "--bundles=app,dmg"],
    environment: {
      APPLE_SIGNING_IDENTITY: "-",
      NESSA_BUILD_TARGET: "stale-target",
      NESSA_BUILD_BUNDLES: "stale-bundle",
      RETAINED: "yes",
    },
    platform: "darwin",
    spawn(command, args, options) {
      calls.push({ command, args, options })
      return { status: 0 }
    },
  })
  assert.equal(status, 0)
  assert.ok(!calls[0].args.includes("--stage=dev"), "private stage option reached Tauri")
  assert.equal(calls[0].options.env.NESSA_STAGE, "dev")
  assert.equal(calls[0].options.env.VITE_NESSA_STAGE, "dev")
  // Build, then staple the disk image, then verify. The staple is between the
  // two because the bundler notarizes the app and builds the image around it,
  // leaving the image itself without a ticket for the verification to find.
  assert.equal(calls.length, 3)
  assert.deepEqual(calls[1].args, ["scripts/desktop/notarize-disk-image.mjs"])
  assert.deepEqual(calls[2].args, ["scripts/desktop/verify-macos-bundle.mjs"])
  for (const call of calls.slice(1)) {
    assert.equal(call.options.env.NESSA_BUILD_TARGET, "aarch64-apple-darwin")
    assert.equal(call.options.env.NESSA_BUILD_BUNDLES, "app,dmg")
    assert.ok(call.options.env.NESSA_BUILD_BUNDLES.split(",").includes("dmg"))
    assert.equal(call.options.env.RETAINED, "yes")
  }
})

/** A disk image that cannot be stapled is not one to go on and verify. */
test("a failed staple stops the build before verification", () => {
  const calls = []
  const status = runDesktopBuild({
    args: ["--bundles", "app,dmg"],
    environment: { APPLE_SIGNING_IDENTITY: "-" },
    platform: "darwin",
    spawn(command, args) {
      calls.push(args.at(-1))
      return { status: args.at(-1).includes("notarize-disk-image") ? 1 : 0 }
    },
  })
  assert.equal(status, 1)
  assert.ok(
    !calls.some((call) => call.includes("verify-macos-bundle")),
    "the bundle was verified although its disk image had no ticket",
  )
})

test("a Linux build verifies its packages and staples nothing", () => {
  const calls = []
  const status = runDesktopBuild({
    args: ["--target", "x86_64-unknown-linux-gnu"],
    environment: {},
    platform: "linux",
    spawn(command, args, options) {
      calls.push({ command, args, options })
      return { status: 0 }
    },
  })
  assert.equal(status, 0)
  assert.equal(calls.length, 2)
  assert.deepEqual(calls[1].args, ["scripts/desktop/verify-linux-bundle.mjs"])
  assert.equal(calls[1].options.env.NESSA_BUILD_TARGET, "x86_64-unknown-linux-gnu")
  assert.equal(calls[1].options.env.NESSA_BUILD_BUNDLES, "deb")
})

test("a Linux build makes exactly what a Linux release builds", () => {
  // The config's "all" would include an AppImage, whose bundler rewrites the
  // runtime (release-assets.mjs says why).
  const calls = []
  const status = runDesktopBuild({
    args: [],
    environment: {},
    platform: "linux",
    spawn(command, args, options) {
      calls.push({ command, args, options })
      return { status: 0 }
    },
  })
  assert.equal(status, 0)
  const bundles = calls[0].args.indexOf("--bundles")
  assert.equal(calls[0].args[bundles + 1], releaseBundles("x86_64-unknown-linux-gnu"))
  assert.equal(calls[1].options.env.NESSA_BUILD_BUNDLES, "deb")
  // A choice of bundles is refused before the build starts, in every form
  // Tauri reads one: the release's bundles are the only Linux build.
  for (const args of [
    ["--bundles", "rpm"],
    ["--bundles", "deb", "rpm"],
    ["--bundles=deb"],
    ["-b", "deb"],
    ["-bdeb"],
    ["-b=deb"],
    ["-db", "appimage"],
    ["--no-bundle"],
  ]) {
    const refused = []
    assert.throws(
      () =>
        runDesktopBuild({
          args,
          environment: {},
          platform: "linux",
          spawn(command, spawnArgs) {
            refused.push(spawnArgs)
            return { status: 0 }
          },
        }),
      /drop --bundles and --no-bundle/,
    )
    assert.deepEqual(refused, [], `${args.join(" ")} started a build`)
  }
})

test("the build's own options go to Tauri, before the runner's arguments", () => {
  for (const [platform, target] of [
    ["linux", "x86_64-unknown-linux-gnu"],
    ["darwin", "aarch64-apple-darwin"],
  ]) {
    const calls = []
    runDesktopBuild({
      args: ["--target", target, "--", "--features", "x"],
      environment: {},
      platform,
      spawn(command, args, options) {
        calls.push({ command, args, options })
        return { status: 0 }
      },
    })
    const args = calls[0].args
    const runner = args.indexOf("--")
    assert.deepEqual(args.slice(runner), ["--", "--features", "x"], platform)
    assert.ok(
      args.indexOf("--config") < runner,
      `${platform}: --config reached the runner`,
    )
    if (platform === "linux")
      assert.ok(args.indexOf("--bundles") < runner, "--bundles reached the runner")
  }
})

test("arguments after -- are the runner's: no option of ours is read there", () => {
  const calls = []
  runDesktopBuild({
    args: ["--", "--bundles", "rpm", "--target", "elsewhere", "--stage", "dev"],
    environment: {},
    platform: "linux",
    spawn(command, args, options) {
      calls.push({ command, args, options })
      return { status: 0 }
    },
  })
  const args = calls[0].args
  assert.deepEqual(args.slice(args.indexOf("--")), [
    "--",
    "--bundles",
    "rpm",
    "--target",
    "elsewhere",
    "--stage",
    "dev",
  ])
  assert.equal(args[args.indexOf("--bundles") + 1], "deb")
  assert.equal(calls[1].options.env.NESSA_BUILD_BUNDLES, "deb")
  assert.equal(calls[1].options.env.NESSA_BUILD_TARGET, undefined)
  assert.equal(calls[0].options.env.NESSA_STAGE, "prod")
  assert.equal(choosesBundles(["-vb", "deb"]), true)
  assert.equal(choosesBundles(["--config", "{}"]), false)
  // Errs toward refusing: an attached value is read as flags.
  assert.equal(choosesBundles(['-c{"bundle":{}}']), true)
  assert.equal(choosesBundles(["--config", '{"bundle":{}}']), false)
})

test("the verifier is told when the build began", () => {
  // It checks the package this build wrote, not one an earlier build left.
  const calls = []
  runDesktopBuild({
    args: [],
    environment: { NESSA_BUILD_STARTED: "1" },
    platform: "linux",
    now: () => 1_790_000_000_000,
    spawn(command, args, options) {
      calls.push({ command, args, options })
      return { status: 0 }
    },
  })
  assert.equal(calls[1].options.env.NESSA_BUILD_STARTED, "1790000000000")
})

test("verification does not inherit artifact selectors without matching arguments", () => {
  const calls = []
  runDesktopBuild({
    args: [],
    environment: {
      NESSA_BUILD_TARGET: "stale-target",
      NESSA_BUILD_BUNDLES: "stale-bundle",
    },
    platform: "darwin",
    spawn(command, args, options) {
      calls.push({ command, args, options })
      return { status: 0 }
    },
  })
  assert.equal(calls[1].options.env.NESSA_BUILD_TARGET, undefined)
  assert.equal(calls[1].options.env.NESSA_BUILD_BUNDLES, undefined)
})

test("runtime preparation assembles supported POSIX resources without enabling Windows", async () => {
  assert.equal(
    config.build.beforeBuildCommand,
    "pnpm build && node scripts/desktop/prepare.mjs",
  )
  const { prepareDesktopRuntime } = await import("./prepare.mjs")
  const loaded = []
  assert.deepEqual(
    await prepareDesktopRuntime({
      platform: "darwin",
      loadMacosRuntime: async () => () => loaded.push("darwin"),
      loadPanelBundle: async () => () => loaded.push("darwin-panel"),
    }),
    { managedGateway: true },
  )
  assert.deepEqual(
    await prepareDesktopRuntime({
      platform: "linux",
      loadLinuxRuntime: async () => () => loaded.push("linux"),
    }),
    { managedGateway: true },
  )
  assert.deepEqual(
    await prepareDesktopRuntime({
      platform: "win32",
      loadMacosRuntime: async () => () => loaded.push("windows-macos"),
      loadLinuxRuntime: async () => () => loaded.push("windows-linux"),
    }),
    { managedGateway: false },
  )
  assert.deepEqual(loaded, ["darwin", "darwin-panel", "linux"])
})

/**
 * The CSP is a string in a JSON file and the ports are a table in another; only
 * a test can hold the two together. A packaged build names the port its own
 * stage listens on, so a stage whose port the policy does not allow produces a
 * bundle where every gateway request is blocked — visible as "gateway
 * unavailable" and a console violation, and only in a packaged build, because
 * `devCsp` is null and neither `tauri dev` nor `pnpm web` enforces this.
 */
test("the content policy reaches every port a stage can listen on", () => {
  const table = JSON.parse(readFileSync("protocol/defaults/gateway-ports.json", "utf8"))
  const config = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"))
  const connect = config.app.security.csp
    .split(";")
    .map((directive) => directive.trim())
    .find((directive) => directive.startsWith("connect-src"))

  for (const [stage, port] of Object.entries(table.stages)) {
    for (const scheme of ["ws", "http"]) {
      assert.ok(
        connect.includes(`${scheme}://127.0.0.1:${port}`) ||
          connect.split(/\s+/).includes(`${scheme}://127.0.0.1:*`),
        `connect-src does not allow ${scheme}://127.0.0.1:${port}, the ${stage} stage's port`,
      )
    }
  }
})

/** The bundler deletes a .app nobody named, and the .app is what is verified. */
test("a macOS build that would not keep the .app is refused before it starts", () => {
  for (const args of [["--bundles", "dmg"], ["--bundles=dmg"], ["-b", "dmg"]]) {
    const started = []
    assert.throws(
      () =>
        runDesktopBuild({
          args,
          environment: { APPLE_SIGNING_IDENTITY: "-" },
          platform: "darwin",
          spawn(command, spawnArgs) {
            started.push(spawnArgs)
            return { status: 0 }
          },
        }),
      /--bundles app,dmg/,
    )
    assert.deepEqual(started, [], `${args.join(" ")} started a build`)
  }
  for (const bundles of ["app", "app,dmg", "dmg,app", "all"]) {
    const status = runDesktopBuild({
      args: ["--bundles", bundles],
      environment: { APPLE_SIGNING_IDENTITY: "-" },
      platform: "darwin",
      spawn: () => ({ status: 0 }),
    })
    assert.equal(status, 0, bundles)
  }
})

/**
 * `just release` picks its macOS bundles only on a Mac, and no pull request job
 * runs the recipe there, so the choice is held to the macOS build's own refusal
 * here, where every platform runs it.
 */
test("the justfile's macOS bundle choices pass the macOS build's own check", () => {
  const recipe = readFileSync("justfile", "utf8")
  for (const name of ["release-bundles", "fast-bundles"]) {
    const [, choice] =
      new RegExp(`^${name} := if os\\(\\) == "macos" \\{ "([^"]*)" \\}`, "m").exec(
        recipe,
      ) ?? []
    assert.ok(choice, `${name} names no macOS choice`)
    const status = runDesktopBuild({
      args: choice.split(" "),
      environment: { APPLE_SIGNING_IDENTITY: "-" },
      platform: "darwin",
      spawn: () => ({ status: 0 }),
    })
    assert.equal(status, 0, `${name}: ${choice}`)
  }
  // The checked choices only matter if every build the recipes run takes
  // them, and no recipe names its own bundles.
  const builds = recipe
    .split("\n")
    .filter((line) => line.includes("scripts/desktop/build.mjs"))
  assert.ok(builds.length > 0, "no recipe runs scripts/desktop/build.mjs")
  for (const line of builds) {
    assert.ok(
      line.includes('{{if mode == "fast" { fast-bundles } else { release-bundles }}}'),
      `build without the checked bundles: ${line.trim()}`,
    )
  }
  const stray = recipe
    .split("\n")
    .filter(
      (line) =>
        line.includes("--bundles") &&
        !line.trimStart().startsWith("#") &&
        !/^(fast|release)-bundles := /.test(line),
    )
  assert.deepEqual(stray, [], "--bundles named outside the checked choices")
})

test("Nessa Panel shares Nessa's page policy and dev server, loads no updater, and owns only the panel window", () => {
  const nessa = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"))
  const panel = JSON.parse(readFileSync("src-tauri/panel/tauri.conf.json", "utf8"))
  const { windows: panelWindows, ...panelApp } = panel.app
  const { windows: nessaWindows, ...nessaApp } = nessa.app
  assert.deepEqual(panelApp, nessaApp)
  assert.equal(panel.plugins, undefined)
  assert.equal(panel.build.devUrl, nessa.build.devUrl)
  assert.equal(panel.version, undefined)
  assert.equal(panel.identifier, `${nessa.identifier}.panel`)
  assert.deepEqual(
    panelWindows.map((window) => window.label),
    ["main"],
  )
  assert.equal(
    nessaWindows.some((window) => window.label === "main"),
    false,
  )
  assert.deepEqual(nessa.bundle.macOS.files, {
    "Library/LoginItems/Nessa Panel.app": "../target/panel-bundle/Nessa Panel.app",
  })
})
