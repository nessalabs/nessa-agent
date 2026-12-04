import assert from "node:assert/strict"
import test from "node:test"

import { teamsGatewayRuleViolations } from "./teams-gateway-rules.mjs"

const predicting = 'if (depth > limit) return { code: "group_too_deep" }'

test("a window file outside the answer readers may not name a refusal code", () => {
  for (const path of [
    "src/desktop/teams/model/team-tree.ts",
    "src/desktop/teams/ui/move-into-dialog.tsx",
    "src/desktop/teams/ui/delete-team-dialog.tsx",
    "src/desktop/settings/ui/teams-tab.tsx",
    "src/desktop/workspace/ui/channel-settings/project-access-page.tsx",
  ])
    assert.equal(teamsGatewayRuleViolations(path, predicting).length, 1, path)
})

test("the answer readers, tests and code outside the window may", () => {
  for (const path of [
    "src/desktop/teams/model/team-page.ts",
    "src/desktop/teams/ui/refusal-text.ts",
    "src/desktop/teams/preview.tsx",
    "src/desktop/teams/ui/teams-ui.test.tsx",
    "src/server/groups.ts",
  ])
    assert.deepEqual(teamsGatewayRuleViolations(path, predicting), [], path)
})

test("text without a code passes", () => {
  assert.deepEqual(
    teamsGatewayRuleViolations(
      "src/desktop/teams/model/team-tree.ts",
      "const group_size = 1",
    ),
    [],
  )
})
