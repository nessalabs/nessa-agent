import assert from "node:assert/strict"
import test from "node:test"
import { heldPermissions, pairedPermissions } from "./permissions.mjs"

const methods = {
  "issues.get": { grant: "issues.read" },
  "sessions.getIdentity": { grant: "sessions.history" },
  "usage.setLimit": { grant: "usage.manage" },
}

test("[AUTHZ-007|test|work-is-what-methods-ask] a held permission is one a method asks for", () => {
  const permissions = {
    "issues.read": { means: "Read issues.", holder: "work" },
    "sessions.history": { means: "Read what is stored.", holder: "read" },
    "usage.manage": { means: "Limits.", holder: "manage" },
  }
  assert.deepEqual(heldPermissions({ permissions }, methods), {
    work: ["issues.read"],
    read: ["sessions.history"],
    manage: ["usage.manage"],
  })
  assert.throws(
    () => heldPermissions({ permissions }, {}),
    /No product method asks for the permission issues\.read/,
  )
  permissions["issues.read"].holder = "wrok"
  assert.throws(() => heldPermissions({ permissions }, methods), /unknown holder wrok/)
  delete permissions["issues.read"].holder
  assert.throws(
    () => heldPermissions({ permissions }, methods),
    /unknown holder undefined/,
  )
})

test("[AUTHZ-008|test|phone-holds-what-its-owner-holds] a phone holds every permission its owner does, once each, the pairing's own first", () => {
  const listed = (pairedReader) =>
    pairedPermissions(
      {
        permissions: {
          "issues.read": { means: "Read issues.", holder: "work" },
          "sessions.history": { means: "Read what is stored.", holder: "read" },
          "usage.manage": { means: "Limits.", holder: "manage" },
        },
        pairedReader,
        gatewayReader: ["issues.read"],
        paired: { permission: "sessions.history" },
      },
      methods,
    )
  assert.deepEqual(listed(["sessions.history"]), {
    phone: ["sessions.history", "issues.read", "usage.manage"],
    reader: ["sessions.history"],
    gateway: ["issues.read"],
  })
  assert.throws(
    () => listed(["sessions.history", "issues.burn"]),
    /the reader's permission issues\.burn/,
  )
  assert.throws(
    () => listed(["sessions.history", "issues.read", "issues.read"]),
    /repeat one/,
  )
  assert.throws(() => listed(["issues.read", "sessions.history"]), /start with/)
})
