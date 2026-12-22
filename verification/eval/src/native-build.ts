import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  statSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { cargoTargetDirectory } from "../../../scripts/cargo-target.mjs"
import { linuxBundles } from "../../../scripts/desktop/bundle-architecture.mjs"
import { repoRoot, webWindowDirectory } from "./capabilities.ts"
import {
  NATIVE_UPDATE_PORT,
  NATIVE_VERSIONS,
  nativeAppDirectory,
  nativePackages,
  VERSION_QUESTION,
} from "./native-app.ts"
import { systemProcesses } from "./process.ts"

const processes = systemProcesses()
const host: Record<string, string> = {}
for (const [name, value] of Object.entries(process.env))
  if (value !== undefined) host[name] = value

async function run(
  command: string,
  args: readonly string[],
  env: Readonly<Record<string, string>> = {},
): Promise<void> {
  const child = processes.spawn({
    command,
    args,
    env: { ...host, ...env },
    cwd: repoRoot,
    tag: `eval-native-${process.pid}`,
    onStdout: (chunk) => process.stdout.write(chunk),
    onStderr: (chunk) => process.stderr.write(chunk),
  })
  const { code, signal } = await child.exited
  if (code !== 0) throw new Error(`${command} ${args[0]} ended with ${code ?? signal}`)
}

function updateConfig(version: string, web: string, publicKey: string): string {
  return JSON.stringify({
    version,
    build: { beforeBuildCommand: null, frontendDist: web },
    plugins: {
      updater: {
        pubkey: publicKey,
        endpoints: [
          `http://127.0.0.1:${NATIVE_UPDATE_PORT}/latest.json?${VERSION_QUESTION}={{current_version}}`,
        ],
        dangerousInsecureTransportProtocol: true,
      },
    },
  })
}

if (process.platform !== "linux" || process.arch !== "x64")
  throw new Error("the native eval build makes the x86_64 Linux package")
const web = webWindowDirectory(process.env, repoRoot)
if (!existsSync(join(web, "nessa-stage.json")))
  throw new Error(`no web window at ${web} (build it with pnpm eval:web)`)

const target = cargoTargetDirectory(repoRoot)
const out = nativeAppDirectory(process.env, repoRoot)
const packages = nativePackages(out)
const keys = mkdtempSync(join(tmpdir(), "nessa-eval-native-keys-"))
const stage = { NESSA_STAGE: "ci", VITE_NESSA_STAGE: "ci" }

async function signingKey(name: string) {
  const path = join(keys, name)
  await run("pnpm", [
    "exec",
    "tauri",
    "signer",
    "generate",
    "--ci",
    "--password",
    "",
    "--write-keys",
    path,
  ])
  return {
    path,
    secret: readFileSync(path, "utf8").trim(),
    public: readFileSync(`${path}.pub`, "utf8").trim(),
  }
}

try {
  rmSync(out, { recursive: true, force: true })
  mkdirSync(out, { recursive: true })
  const own = await signingKey("own.key")
  const stranger = await signingKey("stranger.key")
  for (const [kind, version] of Object.entries(NATIVE_VERSIONS)) {
    await run(
      "pnpm",
      [
        "exec",
        "tauri",
        "build",
        "--debug",
        "--bundles",
        "deb",
        "--config",
        updateConfig(version, web, own.public),
      ],
      {
        ...stage,
        CARGO_TARGET_DIR: target,
        TAURI_SIGNING_PRIVATE_KEY: own.secret,
        TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "",
      },
    )
    const built = join(
      target,
      "debug/bundle",
      linuxBundles("Nessa", version, "amd64").deb,
    )
    const kept = packages[kind as keyof typeof NATIVE_VERSIONS]
    copyFileSync(built, kept)
    if (kind === "newer") copyFileSync(`${built}.sig`, packages.signature)
  }
  const again = join(keys, "newer.deb")
  copyFileSync(packages.newer, again)
  await run("pnpm", [
    "exec",
    "tauri",
    "signer",
    "sign",
    "--private-key-path",
    stranger.path,
    "--password",
    "",
    again,
  ])
  copyFileSync(`${again}.sig`, packages.strangerSignature)
  await run("cargo", [
    "build",
    "--locked",
    "-p",
    "nessa-app",
    "--no-default-features",
    "--example",
    "app_package_acceptance",
  ])
  copyFileSync(
    join(target, "debug/examples/app_package_acceptance"),
    packages.packageWindows,
  )
  for (const path of Object.values(packages))
    process.stdout.write(`${path} ${statSync(path).size} bytes\n`)
} finally {
  rmSync(keys, { recursive: true, force: true })
}
