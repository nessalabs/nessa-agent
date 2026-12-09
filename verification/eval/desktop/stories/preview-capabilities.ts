import assert from "node:assert/strict"
import { readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { repoRoot } from "../../src/capabilities.ts"
import { gateway, story } from "../../src/index.ts"

export default story(
  {
    rule: "PREVIEW-008",
    scenario: "desktop-capability-manifests-forbid-remote",
    needs: ["world.local"],
    world: { gateway: gateway.local() },
  },
  async () => {
    const directory = join(repoRoot, "src-tauri", "capabilities")
    const manifests = readdirSync(directory)
      .filter((name) => name.endsWith(".json"))
      .sort()
    assert.ok(manifests.length > 0, "the desktop capability manifests must be present")
    for (const name of manifests) {
      const capability = JSON.parse(
        readFileSync(join(directory, name), "utf8"),
      ) as Record<string, unknown>
      assert.equal(
        Object.hasOwn(capability, "remote"),
        false,
        `capability manifest ${name} must not grant remote privileges`,
      )
    }
  },
)
