import assert from "node:assert/strict"
import { mkdirSync } from "node:fs"
import { join } from "node:path"
import { repoRoot } from "../../src/capabilities.ts"
import { gateway, story, systemProcesses } from "../../src/index.ts"
import { nativeAppDirectory, nativePackages } from "../../src/native-app.ts"
import { builtApp } from "../native-app/built-app.ts"

const SAID = [
  "Stop confirmed exact fixture-calendar destruction",
  "uninstall/reopen confirmed fixture-calendar absent and fixture-notes bytes unchanged",
  "fixture-calendar rendered at 137px, stopped and uninstalled; fixture-notes still renders at 173px from unchanged stored bytes",
]

export default story(
  {
    rule: "BUILTAPP-002",
    scenario: "app-packages-open-stop-and-uninstall-in-real-windows",
    needs: ["world.local", "world.window.native"],
    world: { gateway: gateway.local() },
  },
  async ({ world, abort }) => {
    const { packageWindows } = nativePackages(nativeAppDirectory(process.env, repoRoot))
    const app = await builtApp(world, abort)
    let kept: readonly string[]
    try {
      const store = join(app.root, "packages")
      mkdirSync(store)
      const ran = await systemProcesses().runUntil(
        {
          command: packageWindows,
          args: [store],
          env: app.env,
          cwd: app.root,
          tag: world.id,
        },
        abort,
      )
      assert.equal(ran.status, 0, ran.stderr)
      for (const line of SAID)
        assert.ok(ran.stdout.includes(line), `it did not say ${line}:\n${ran.stdout}`)
    } finally {
      kept = await app.stop()
    }
    assert.deepEqual(kept, [], "a package window left a process behind")
  },
)
