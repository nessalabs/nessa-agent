import {
  copyFileSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  statSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { basename, join } from "node:path"
import { parseArgs } from "node:util"
import { cargoTargetDirectory } from "../../../../scripts/cargo-target.mjs"
import {
  CHECK_ONLY_SIGNATURE,
  defaultArtifacts,
  updaterTarget,
} from "../../../../scripts/desktop/updater-manifest.mjs"
import { repoRoot } from "../../src/capabilities.ts"
import { localUpdater, NATIVE_VERSIONS } from "../../src/native-app.ts"
import { systemProcesses } from "../../src/process.ts"
import { realTimer } from "../../src/time.ts"
import { serveRelease } from "./release-server.ts"

const { values } = parseArgs({
  options: { artifact: { type: "string" }, "check-only": { type: "boolean" } },
  strict: true,
})
const { version } = JSON.parse(
  readFileSync(join(repoRoot, "src-tauri/tauri.conf.json"), "utf8"),
) as { version: string }
const updater = localUpdater()

function builtPackage(): string {
  const places = values.artifact
    ? [values.artifact]
    : defaultArtifacts(process.platform, version, cargoTargetDirectory(repoRoot))
  const found = places.find((place) => existsSync(place))
  if (!found)
    throw new Error(
      `no release at ${places.join(" or ")} (build it with pnpm app:build, or pass --artifact)`,
    )
  const directory = mkdtempSync(join(tmpdir(), "nessa-update-"))
  process.once("exit", () => rmSync(directory, { recursive: true, force: true }))
  for (const signal of ["SIGINT", "SIGTERM"] as const)
    process.once(signal, () => process.exit(1))
  const kept = join(directory, basename(found))
  copyFileSync(found, kept)
  return kept
}

function signatureOf(path: string): string {
  if (
    !process.env.TAURI_SIGNING_PRIVATE_KEY &&
    !process.env.TAURI_SIGNING_PRIVATE_KEY_PATH
  )
    throw new Error(
      "set TAURI_SIGNING_PRIVATE_KEY_PATH to the key releases are signed with",
    )
  const env: Record<string, string> = { TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "" }
  for (const [name, value] of Object.entries(process.env))
    if (value !== undefined) env[name] = value
  const signed = systemProcesses().run(
    "pnpm",
    ["exec", "tauri", "signer", "sign", path],
    env,
    `eval-update-${process.pid}`,
  )
  if (signed.status !== 0) throw new Error(`could not sign ${path}: ${signed.stderr}`)
  return readFileSync(`${path}.sig`, "utf8").trim()
}

const path = values["check-only"] ? undefined : builtPackage()
await serveRelease({
  version: path ? version : "99.0.0",
  target: updaterTarget(process.platform, process.arch),
  package: path,
  signature: path ? signatureOf(path) : CHECK_ONLY_SIGNATURE,
  publishedAt: realTimer().wallNow?.() ?? 0,
  asked: (what) => process.stdout.write(`asked for ${what}\n`),
})
process.stdout.write(
  path
    ? `Serving ${basename(path)} (${statSync(path).size} bytes) as ${version}. Build, install and start the older app:

  pnpm app:build --config '${JSON.stringify({ version: NATIVE_VERSIONS.older, plugins: { updater } })}'

Install update ${version} from the panel. The app should restart as ${version}.
`
    : `Announcing 99.0.0 with nothing behind it, so an install is refused. Start a dev run:

  pnpm tauri dev --config '${JSON.stringify({ plugins: { updater } })}'
`,
)
