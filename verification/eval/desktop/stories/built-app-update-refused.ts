import assert from "node:assert/strict"
import { gateway, story, waitFor } from "../../src/index.ts"
import { NATIVE_VERSIONS } from "../../src/native-app.ts"
import { NESSA } from "../native-app/built-app.ts"
import { installs, runsInstalledBytes, withOfferedUpdate } from "../native-app/update.ts"

export default story(
  {
    rule: "APPUPDATE-001",
    scenario: "release-signed-by-another-key-is-refused",
    needs: ["world.local", "world.window.native"],
    world: { gateway: gateway.local() },
  },
  async ({ world, abort }) => {
    const kept = await withOfferedUpdate(
      world,
      abort,
      "strangerSignature",
      async ({ app, panel, releases, take }) => {
        const before = app.running(NESSA)
        assert.equal(before.length, 1)
        await take()
        await panel.until<string | null>(
          `return document.querySelector('.nessa-update-tab [role="alert"]')?.textContent ?? null`,
          (statement) =>
            statement ===
            "The download did not finish. Nessa is still on the version it had.",
          "the update tab to refuse the release",
        )
        assert.equal(releases.downloads(), 1, "the refused bytes were downloaded")
        await waitFor(
          () => app.output(),
          (output) => /signature/i.test(output),
          abort,
          "the app to name the signature as the cause",
        )
        assert.equal(installs(app), 0, "a package signed by another key was installed")
        assert.deepEqual(app.running(NESSA), before)
        assert.ok(runsInstalledBytes(before[0], app.binary(NESSA)))
        assert.ok(!releases.checkedBy.includes(NATIVE_VERSIONS.newer))
      },
    )
    assert.deepEqual(kept, [], "the built app left a process behind")
  },
)
