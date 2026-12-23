import assert from "node:assert/strict"
import test from "node:test"
import { phonePermissions, workPermissions } from "./permissions.mjs"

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
  delete permissions["issues.read"].holder
  assert.throws(() => workPermissions({ permissions }, methods), /exactly one of holder/)
})

test("[AUTHZ-008|test|phone-holds-what-it-calls] the phone's list names permissions methods ask for, once each", () => {
  assert.deepEqual(phonePermissions({ ownerPhone: ["issues.read"] }, methods), [
    "issues.read",
  ])
  assert.throws(
    () => phonePermissions({ ownerPhone: ["issues.burn"] }, methods),
    /the phone's permission issues\.burn/,
  )
  assert.throws(
    () => phonePermissions({ ownerPhone: ["issues.read", "issues.read"] }, methods),
    /repeat one/,
  )
})
