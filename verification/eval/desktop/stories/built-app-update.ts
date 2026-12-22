import assert from "node:assert/strict"
import { gateway, story, waitFor } from "../../src/index.ts"
import { NATIVE_VERSIONS } from "../../src/native-app.ts"
import { NESSA, PANEL } from "../native-app/built-app.ts"
import { installs, runsInstalledBytes, withOfferedUpdate } from "../native-app/update.ts"

export default story(
  {
    rule: "APPUPDATE-001",
    scenario: "signed-release-installs-and-restarts",
    needs: ["world.local", "world.window.native"],
    world: { gateway: gateway.local() },
  },
  async ({ world, abort }) => {
    const kept = await withOfferedUpdate(
      world,
      abort,
      "signature",
      async ({ app, releases, take }) => {
        const [before] = app.running(NESSA)
        assert.deepEqual(
          [installs(app), releases.downloads()],
          [0, 0],
          "nothing is downloaded before the offer is taken",
        )
        await take()
        await waitFor(
          () => releases.checkedBy,
          (checks) => checks.includes(NATIVE_VERSIONS.newer),
          abort,
          "the installed release to start and ask for a release itself",
        )
        assert.deepEqual([installs(app), releases.downloads()], [1, 1])
        for (const name of [NESSA, PANEL])
          await waitFor(
            () => app.running(name),
            (pids) =>
              pids.length === 1 &&
              pids[0] !== before &&
              runsInstalledBytes(pids[0], app.binary(name)),
            abort,
            `one ${name} to run from the installed release`,
          )
      },
    )
    assert.deepEqual(kept, [], "the built app left a process behind")
  },
)
