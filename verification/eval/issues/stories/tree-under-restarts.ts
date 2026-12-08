import { modelRun } from "../../src/index.ts"
import { comment } from "../actions/comment.ts"
import { moveStatus } from "../actions/move-status.ts"
import { openIssue } from "../actions/open-issue.ts"
import { reparent } from "../actions/reparent.ts"
import { acknowledgedWritesSurvive } from "../invariants/acknowledged-writes-survive.ts"
import { countsMatchChildren } from "../invariants/counts-match-children.ts"
import { numbersUnique } from "../invariants/numbers-unique.ts"
import { treeStaysATree } from "../invariants/tree-stays-a-tree.ts"
import { GATEWAY_ONLY, gatewayWorld } from "../world.ts"

export default modelRun({
  name: "issue-tree-under-restarts",
  rules: ["ISSUE-011"],
  needs: GATEWAY_ONLY,
  world: gatewayWorld(),
  actions: [openIssue, comment, moveStatus, reparent],
  invariants: [
    numbersUnique,
    countsMatchChildren,
    treeStaysATree,
    acknowledgedWritesSurvive,
  ],
  envelope: { faults: ["restart"] },
  steps: 60,
})
