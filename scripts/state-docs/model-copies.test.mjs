import { test } from "node:test"
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"

const tla = (path) =>
  readFileSync(
    fileURLToPath(new URL(`../../docs/state/tla/${path}`, import.meta.url)),
    "utf8",
  )

const copies = [
  ["services/sdk/MidTurnInput.tla", "services/sdk/MidTurnInputCodex.tla"],
  [
    "services/gateway/DeploymentLeader.tla",
    "services/gateway/DeploymentLeaderEffects.tla",
  ],
  ["services/gateway/SandboxTurn.tla", "services/gateway/SandboxTurnDefences.tla"],
  ["services/gateway/ModelEgress.tla", "services/gateway/ModelEgressBudget.tla"],
  ["services/gateway/SandboxLifecycle.tla", "services/gateway/SandboxLostWake.tla"],
  [
    "services/gateway/SandboxController.tla",
    "services/gateway/SandboxControllerRestore.tla",
  ],
  [
    "services/gateway/SandboxController.tla",
    "services/gateway/SandboxControllerLost.tla",
  ],
  [
    "services/gateway/SandboxController.tla",
    "services/gateway/SandboxControllerForfeit.tla",
  ],
  [
    "services/gateway/ProviderMirrorSync.tla",
    "services/gateway/ProviderMirrorScopes.tla",
  ],
]

const withoutModuleLine = (text) => text.replace(/^-+ MODULE \w+ -+$/m, "")

test("a model copied for a second page differs from its source only in the MODULE line", () => {
  for (const [source, copy] of copies) {
    assert.match(tla(copy), /^-+ MODULE \w+ -+$/m, copy)
    assert.equal(
      withoutModuleLine(tla(copy)),
      withoutModuleLine(tla(source)),
      `${copy} drifted from ${source}`,
    )
  }
})
