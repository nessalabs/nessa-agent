import assert from "node:assert/strict"
import test from "node:test"
import { callsIn, clientCall, namesProblems } from "./names.mjs"
import { heldGrantsIn, namesInput, pluginMethodsIn } from "./names-input.mjs"

const real = namesInput()

/** Break one thing in a copy of the real table, or of what it is held against. */
function broken(change) {
  const input = structuredClone(real)
  change(input)
  return namesProblems(input)
}

function finds(change, problem) {
  const problems = broken(change)
  assert.ok(
    problems.some((found) => problem.test(found)),
    `expected ${problem}, found: ${problems.join("\n") || "nothing"}`,
  )
}

test("[NAMES-001|test|table-as-it-is] the table holds for this checkout", () => {
  assert.deepEqual(namesProblems(real), [])
})

test("[NAMES-001|test|row-missing] a thing on the wire needs a row", () => {
  finds(({ manifest }) => {
    manifest.methods["group.merge"] = { params: null, grant: null }
  }, /method group\.merge has no row/)
  finds(({ manifest }) => {
    manifest.events["group.merged"] = "GroupView"
  }, /event group\.merged has no row/)
})

test("[NAMES-001|test|row-left-over] a row for something gone is refused", () => {
  finds(
    ({ manifest }) => delete manifest.methods["group.rename"],
    /method group\.rename, which is gone/,
  )
  finds(({ names }) => (names.moving["group.merge"] = "Soon."), /was moving and is gone/)
  finds(({ names }) => (names.types.NoSuchType = "Other"), /type NoSuchType is not/)
  finds(
    ({ names }) => (names.fields.Issue.noSuchField = "other"),
    /field Issue\.noSuchField is not/,
  )
  finds(
    ({ names }) => (names.errors.IssueErrorCode.no_such_code = "other"),
    /IssueErrorCode no_such_code is not/,
  )
  finds(({ manifest }) => {
    manifest.events["browser.agent"] = null
  }, /browser\.agent is declared now/)
})

test("[NAMES-002|test|one-name-twice] two things never get one name", () => {
  finds(({ names }) => {
    names.methods["issue.read"].name = "issues.list"
  }, /methods .*would all be called issues\.list/)
  finds(({ names }) => {
    names.types.Issue = "SessionView"
  }, /types .*would all be called SessionView/)
  finds(({ names }) => {
    names.fields.Issue.title = "status"
  }, /fields of Issue:.*would all be called status/)
  finds(({ names }) => {
    names.errors.GroupErrorCode = { group_not_found: "box_not_found" }
  }, /error codes .*would all be called box_not_found/)
})

test("[NAMES-002|test|listed-merge] a listed merge is allowed, and only as listed", () => {
  const merge = ({ names }) => {
    const row = names.methods["conversation.observe"]
    Object.assign(row, { name: "sessions.list", client: "sessions.list" })
    names.mergedMethods["sessions.list"] = ["conversation.list", "conversation.observe"]
  }
  assert.deepEqual(broken(merge), [])
  finds((input) => {
    merge(input)
    input.names.mergedMethods["sessions.list"].push("conversation.read")
  }, /would all be called sessions\.list/)
})

test("[NAMES-003|test|unknown-words] a name is a listed noun and a listed verb", () => {
  finds(({ names }) => {
    names.methods["issue.read"].name = "issues.fetch"
  }, /issues\.fetch is not a listed noun with a listed verb/)
  finds(({ names }) => {
    names.methods["issue.read"].name = "issue.get"
  }, /issue\.get is not a listed noun/)
  finds(({ names }) => (names.verbs.fetch = "Get."), /verb fetch is explained but/)
  finds(({ names }) => {
    names.events["issue.changed"].name = "issues.change"
  }, /issues\.change is not a noun and something that happened/)
})

test("[NAMES-003|test|area-and-client] the area and the client call follow the name", () => {
  finds(({ names }) => {
    names.methods["issue.read"].area = "desk"
  }, /issues\.get belongs to work, not desk/)
  finds(({ names }) => {
    names.methods["group.rename"].client = "organization.rename"
  }, /the client call is organization\.renameGroup/)
  finds(({ names }) => {
    names.nouns.issues.area = "desk"
  }, /noun issues is in desk/)
})

test("[NAMES-003|test|client-calls] calls read as one phrase", () => {
  const calls = {
    "sessions.send": "sessions.send",
    "groups.rename": "organization.renameGroup",
    "groups.listMembers": "organization.listGroupMembers",
    "shares.listReceived": "sharing.listReceivedShares",
    "grants.follow": "sharing.followGrants",
  }
  for (const [name, call] of Object.entries(calls))
    assert.equal(clientCall(name, real.names), call)
})

test("[NAMES-003|test|list-answers-items] what is called a list answers items", () => {
  finds(({ names }) => {
    delete names.fields[real.manifest.methods["conversation.list"].result]
  }, /sessions\.list lists, but its answer has no items/)
})

test("[NAMES-003|test|retired-words] no old word survives in a new name", () => {
  finds(({ names }) => {
    delete names.fields.ConversationSendParams
  }, /ConversationSendParams\.conversationId keeps a retired word/)
  finds(({ names }) => {
    delete names.fields.EnterpriseInviteParams
  }, /EnterpriseInviteParams\.expectedRevision: a guard is if/)
})

test("[NAMES-004|test|no-wider-holder] a permission comes with exactly one held grant", () => {
  finds(({ names }) => {
    names.methods["conversation.send"].permission = "sessions:history"
  }, /conversation\.send: sessions:history comes with conversation\.read/)
  finds(({ names }) => delete names.narrowed["enterprise.people"], /enterprise\.people: /)
  finds(({ names }) => {
    names.narrowed["conversation.send"] = "No reason."
  }, /conversation\.send: /)
  finds(({ names }) => {
    names.methods["conversation.send"].permission = null
  }, /exactly when it has a grant/)
})

test("[NAMES-004|test|one-vocabulary] plugins and policy use the listed permissions", () => {
  finds(({ names }) => {
    names.pluginPermissions.send = ["sessions:talk"]
  }, /plugin permission send: sessions:talk is not listed/)
  finds(
    ({ names }) => delete names.pluginPermissions.send,
    /plugin permission send has no/,
  )
  finds(
    ({ policyActions }) => policyActions.push("page.burn"),
    /policy action page\.burn/,
  )
})

test("[NAMES-005|test|plugin-flag] the table and the gateway agree on plugins", () => {
  finds(({ pluginMethods }) => pluginMethods.add("group.rename"), /plugins can call it/)
  finds(
    ({ pluginMethods }) => pluginMethods.delete("issue.read"),
    /plugins cannot call it/,
  )
})

test("[NAMES-005|test|own-callers] what our plugins and examples call is marked", () => {
  finds(
    ({ calls }) => calls.get("experiments").add("issue.read"),
    /issue\.read: is called/,
  )
  finds(({ calls }) => calls.get("side-chat").add("group.rename"), /which plugins cannot/)
  finds(({ calls }) => calls.set("side-chat", new Set()), /side-chat calls nothing/)
})

test("[NAMES-006|test|two-sessions] a sign-in never keeps the word session", () => {
  finds(({ names }) => {
    names.methods["auth.session"].name = "sessions.get"
  }, /auth\.session said session before/)
  finds(({ names }) => delete names.types.SessionCloseReason, /type SessionCloseReason/)
  finds(
    ({ names }) => delete names.errors.VaultErrorCode.vault_session_closed,
    /value vault_session_closed said session/,
  )
})

test("[NAMES-005|test|reading-sources] calls are read, and an unknown one is not skipped", () => {
  const methods = new Set(["issue.read", "conversation.create"])
  const page = { how: "plugin page" }
  assert.deepEqual(
    [...callsIn('call("issue.read"); x("a.b")', methods, page)],
    ["issue.read"],
  )
  const program = { how: "client", flat: { createThread: ["conversation.create"] } }
  assert.deepEqual(
    [
      ...callsIn(
        "client.createThread(); client.issue.read(); client.close()",
        methods,
        program,
      ),
    ],
    ["issue.read", "conversation.create"],
  )
  assert.throws(() => callsIn("client.other()", methods, program), /client\.other/)
  assert.throws(() => callsIn("client.issue.other()", methods, program), /issue\.other/)
  assert.throws(() => pluginMethodsIn("", ""), /APP_METHODS/)
  assert.throws(
    () => pluginMethodsIn("const APP_METHODS: [&str; 1] = [TAB];", ""),
    /names TAB/,
  )
  assert.throws(
    () => pluginMethodsIn('const APP_METHODS: [&str; 2] = ["a.b"];', ""),
    /partly read/,
  )
})

test("[NAMES-004|test|reading-policies] the held grant is read from the permit alone", () => {
  const policies = `@id("one")
permit (principal, action == Nessa::Action::"group.manage", resource)
when { principal.grants.contains({ action: "credential.manage" }) };
@id("two")
forbid (principal, action == Nessa::Action::"page.read", resource)
when { principal.grants.contains({ action: "server.read" }) };`
  assert.deepEqual(heldGrantsIn(policies), { "group.manage": "credential.manage" })
})
