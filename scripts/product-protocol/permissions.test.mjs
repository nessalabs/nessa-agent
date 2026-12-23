import assert from "node:assert/strict"
import test from "node:test"
import { workPermissions } from "./permissions.mjs"

const methods = { "issue.read": { grant: "issues.read" } }

test("[AUTHZ-007|test|work-is-what-methods-ask] a work permission is one a method asks for", () => {
  const permissions = {
    "issues.read": { means: "Read issues.", holder: "work" },
    "usage.manage": { means: "Limits.", heldWith: "credential.manage" },
  }
  assert.deepEqual(workPermissions({ permissions }, methods), ["issues.read"])
  assert.throws(
    () => workPermissions({ permissions }, {}),
    /No product method asks for the permission issues\.read/,
  )
  permissions["issues.read"].holder = "wrok"
  assert.throws(() => workPermissions({ permissions }, methods), /unknown holder wrok/)
})
