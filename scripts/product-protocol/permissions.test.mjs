import assert from "node:assert/strict"
import test from "node:test"
import { heldPermissions, pairedPermissions } from "./permissions.mjs"

const methods = {
  "issue.read": { grant: "issues.read" },
  "conversation.whoami": { grant: "sessions.history" },
}

test("[AUTHZ-007|test|work-is-what-methods-ask] a held permission is one a method asks for", () => {
  const permissions = {
    "issues.read": { means: "Read issues.", holder: "work" },
    "sessions.history": { means: "Read what is stored.", holder: "read" },
    "usage.manage": { means: "Limits.", heldWith: "credential.manage" },
  }
  const alsoHeld = ["app.identity"]
  assert.deepEqual(heldPermissions({ permissions, alsoHeld }, methods), {
    work: ["issues.read"],
    read: ["sessions.history"],
    known: ["app.identity", "issues.read", "sessions.history"],
  })
  assert.throws(
    () => heldPermissions({ permissions, alsoHeld }, {}),
    /No product method asks for the permission issues\.read/,
  )
  assert.throws(
    () => heldPermissions({ permissions, alsoHeld: ["issues.read"] }, methods),
    /issues\.read is listed twice/,
  )
  permissions["issues.read"].holder = "wrok"
  assert.throws(
    () => heldPermissions({ permissions, alsoHeld }, methods),
    /unknown holder wrok/,
  )
  delete permissions["issues.read"].holder
  assert.throws(
    () => heldPermissions({ permissions, alsoHeld }, methods),
    /exactly one of holder/,
  )
})

test("[AUTHZ-008|test|phone-holds-what-it-calls] a paired list names permissions methods ask for, once each, the pairing's own first", () => {
  const listed = (ownerPhone) =>
    pairedPermissions(
      {
        ownerPhone,
        pairedReader: ["sessions.history"],
        paired: { permission: "sessions.history" },
      },
      methods,
    )
  assert.deepEqual(listed(["sessions.history", "issues.read"]), {
    phone: ["sessions.history", "issues.read"],
    reader: ["sessions.history"],
  })
  assert.throws(
    () => listed(["sessions.history", "issues.burn"]),
    /the phone's permission issues\.burn/,
  )
  assert.throws(
    () => listed(["sessions.history", "issues.read", "issues.read"]),
    /repeat one/,
  )
  assert.throws(() => listed(["issues.read", "sessions.history"]), /start with/)
})
