import { existsSync, readFileSync, readlinkSync } from "node:fs"
import { join } from "node:path"
import { updaterArtifacts } from "../../../../scripts/desktop/release-assets.mjs"
import type { World } from "../../src/api.ts"
import { repoRoot } from "../../src/capabilities.ts"
import { waitFor } from "../../src/index.ts"
import {
  NATIVE_VERSIONS,
  nativeAppDirectory,
  type NativePackages,
  nativePackages,
} from "../../src/native-app.ts"
import { type BuiltApp, builtApp, NESSA, PANEL } from "./built-app.ts"
import { type ReleaseServer, serveRelease } from "./release-server.ts"
import { ENTER, type NativePage } from "./webdriver.ts"

const [{ key: RELEASE_KEY }] = updaterArtifacts(
  "Nessa",
  NATIVE_VERSIONS.newer,
  "x86_64-unknown-linux-gnu",
)
const INSTALL = `button[aria-label="Install update ${NATIVE_VERSIONS.newer}"]`

export type OfferedUpdate = {
  readonly app: BuiltApp
  readonly panel: NativePage
  readonly releases: ReleaseServer
  take(): Promise<void>
}

export async function withOfferedUpdate(
  world: World,
  abort: AbortSignal,
  signedBy: keyof Pick<NativePackages, "signature" | "strangerSignature">,
  check: (offered: OfferedUpdate) => Promise<void>,
): Promise<readonly string[]> {
  const packages = nativePackages(nativeAppDirectory(process.env, repoRoot))
  const releases = await serveRelease({
    version: NATIVE_VERSIONS.newer,
    target: RELEASE_KEY,
    package: packages.newer,
    signature: readFileSync(packages[signedBy], "utf8").trim(),
    publishedAt: world.clock.wallNow(),
  })
  try {
    const app = await builtApp(world, abort)
    let kept: readonly string[]
    try {
      const panel = await app.drive(PANEL)
      app.start(NESSA)
      await waitFor(
        () => releases.checkedBy,
        (checks) => checks.includes(NATIVE_VERSIONS.older),
        abort,
        "the older app to ask for a release",
      )
      await check({ app, panel, releases, take: () => panel.type(INSTALL, ENTER) })
    } catch (error) {
      throw new Error(`${String(error)}\n${app.output().slice(-4_000)}`, { cause: error })
    } finally {
      kept = await app.stop()
    }
    return kept
  } finally {
    await releases.close()
  }
}

export function installs(app: BuiltApp): number {
  const record = join(app.root, "installed/installs")
  return existsSync(record) ? readFileSync(record, "utf8").trim().split("\n").length : 0
}

export function runsInstalledBytes(pid: number, binary: string): boolean {
  try {
    return readlinkSync(`/proc/${pid}/exe`) === binary
  } catch {
    return false
  }
}
