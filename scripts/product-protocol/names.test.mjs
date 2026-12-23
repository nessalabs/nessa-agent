import assert from "node:assert/strict"
import test from "node:test"
import { callsIn, clientCall, namesProblems } from "./names.mjs"
import {
  namesInput,
  pairedIn,
  pluginCallsIn,
  pluginMethodsIn,
  policyIn,
  secondChecksIn,
} from "./names-input.mjs"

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
  finds(({ names }) => {
    names.values.TabKind.no_such_kind = "other"
  }, /TabKind no_such_kind is not/)
  finds(({ manifest }) => {
    manifest.events["browser.agent"] = null
  }, /browser\.agent is declared now/)
})

test("[NAMES-002|test|one-name-twice] two things never get one name", () => {
  finds(({ names }) => {
    names.methods["issue.read"].name = "issues.list"
  }, /methods .*would all be called issues\.list/)
  finds(({ names }) => {
    names.methods["issue.read"].client = "issues.list"
  }, /client calls of .*would all be called issues\.list/)
  finds(({ names }) => {
    names.undeclaredEvents["browser.agent"].name = "issues.changed"
  }, /events .*would all be called issues\.changed/)
  finds(({ names }) => {
    names.values.WorkspacePaneKind.widget = "plugin"
  }, /values of WorkspacePaneKind: .*would all be called plugin/)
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
  finds((input) => {
    merge(input)
    input.names.mergedMethods["sessions.list"] = ["conversation.list", "issue.list"]
  }, /would all be called sessions\.list/)
})

test("[NAMES-003|test|unknown-words] a name is a listed noun and a listed verb", () => {
  finds(({ names }) => {
    names.methods["issue.read"].name = "issues.fetch"
  }, /issues\.fetch is not a listed noun with a listed verb/)
  finds(({ names }) => {
    names.methods["issue.read"].name = "issue.get"
  }, /issue\.get is not a listed noun/)
  finds(({ names }) => {
    names.events["issue.changed"].area = "desk"
  }, /event issue\.changed: issues\.changed is not a noun/)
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
  const words = ["conversationId", "channelId", "executionId", "subscriptionId"]
  for (const word of [
    ...words,
    "chatTitle",
    "threadId",
    "ChatThread",
    "mimeType",
    "appId",
  ])
    finds(
      ({ definitions }) => {
        definitions.Issue.properties[word] = { type: "string" }
      },
      new RegExp(`field Issue\\.${word} keeps a retired word`),
    )
  finds(({ names }) => delete names.types.ConversationView, /type ConversationView keeps/)
  finds(({ names }) => delete names.values.TabKind, /value TabKind chat keeps/)
  finds(
    ({ names }) => delete names.values["IssueActor.kind"],
    /value IssueActor\.kind thread keeps/,
  )
})

test("[NAMES-003|test|one-spelling] guards, pages and moments are spelled one way", () => {
  const unnamed = (type, problem) =>
    finds(({ names }) => delete names.fields[type], problem)
  unnamed("GroupRenameParams", /GroupRenameParams\.revision: revision is a guard/)
  unnamed(
    "DecisionSetHelperParams",
    /DecisionSetHelperParams\.baseRev: baseRev is a guard/,
  )
  unnamed("ConversationObserveParams", /ConversationObserveParams\.cursor: a guard is if/)
  unnamed(
    "ConversationObserveResult",
    /ConversationObserveResult\.cursor: an answer goes on/,
  )
  unnamed("SessionChallenge", /SessionChallenge\.expiresAt is in seconds/)
  finds(({ names }) => {
    names.fields.SessionChallenge.expiresAt = "expiresAtMs"
  }, /SessionChallenge\.expiresAt is in seconds and is called expiresAtMs/)
  finds(({ definitions }) => {
    definitions.SessionChallenge.properties.expiresAt.description = "Later."
  }, /names no unit/)
  finds(({ definitions }) => {
    definitions.GroupRenameParams.properties.pageSize = { type: "integer" }
  }, /GroupRenameParams\.pageSize: a guard is if/)
  finds(({ names }) => {
    names.notGuards["GroupRenameParams.revision"] = "No reason."
  }, /GroupRenameParams\.revision: ifRevision is a guard/)
})

test("[NAMES-004|test|right-fits] a permission is about the thing and what is done to it", () => {
  const permission = (method, name, problem) =>
    finds(({ names }) => {
      names.methods[method].permission = name
    }, problem)
  permission("conversation.send", "sessions:read", /sessions:read for sessions\.send/)
  permission("conversation.read", "sessions:write", /sessions:write for sessions\.get/)
  permission("conversation.send", "projects:write", /projects:write is not about/)
  permission("conversation.send", "sessions:talk", /sessions:talk is not a listed/)
  permission("conversation.send", null, /exactly when it has a grant/)
  finds(({ names }) => {
    names.unexpectedRights["conversation.send"] = "No reason."
  }, /unexpectedRights says why, or goes/)
  finds(({ names }) => {
    names.permissions["sessions:talk"] = { means: "Talk.", heldWith: "server.read" }
  }, /permission sessions:talk has no method/)
})

test("[NAMES-004|test|no-wider-holder] a permission stands for one decision of today's policy", () => {
  finds(({ names }) => {
    names.methods["conversation.read"].permission = "sessions:history"
  }, /conversation\.read: sessions:history comes with conversation\.read/)
  finds(({ names }) => {
    names.methods["accountKey.approve"].permission = "accountKey:read"
  }, /accountKey:read has methods the policy decides in another way/)
  finds(({ names }) => delete names.narrowed["enterprise.people"], /enterprise\.people: /)
  finds(({ names }) => {
    names.narrowed["conversation.send"] = "No reason."
  }, /conversation\.send: .*narrowed must/)
  finds(({ policy }) => delete policy["page.share"], /never permits page\.share/)
  finds(({ names }) => {
    names.secondChecks["page_builds.rs"]["conversation.write"] = "artifacts:burn"
  }, /secondChecks page_builds\.rs: artifacts:burn/)
  finds(({ secondChecks }) => {
    secondChecks["issues.rs"] = { "owner.surface": true }
  }, /second check issues\.rs owner\.surface has no row/)
  finds(({ paired }) => paired.reads.delete("grants.page"), /paired read grants\.page/)
  finds(({ paired }) => paired.commands.add("issue.read"), /paired command issue\.read/)
  finds(({ names }) => {
    names.paired.permission = "sessions:peek"
  }, /paired: sessions:peek is not listed/)
})

test("[NAMES-004|test|policy-actions] every action of the policy has a row", () => {
  finds(
    ({ policyActions }) => policyActions.push("page.burn"),
    /policy action page\.burn/,
  )
  finds(({ names }) => {
    names.policyChecks["page.burn"] = "pages:burn"
  }, /policy action page\.burn is gone/)
})

test("[NAMES-005|test|plugin-rights] what a plugin gains or loses is written down", () => {
  finds(
    ({ names }) => delete names.pluginPermissions.send,
    /plugin permission send has no/,
  )
  finds(({ names }) => {
    names.pluginPermissions.send = ["sessions:talk"]
  }, /plugin permission send: sessions:talk is not listed/)
  finds(({ names }) => {
    names.pluginPermissions.issues = []
  }, /plugin permission issues loses issue\.create/)
  finds(({ names }) => {
    names.pluginPermissions.list = ["sessions:write"]
  }, /plugin permission list gains/)
  finds(({ names }) => {
    names.methods["conversation.fork"].pluginPermission = ["sessions:write"]
  }, /plugin permission create gains .*conversation\.fork/)
  finds(({ names }) => {
    names.methods["conversation.fork"].pluginPermission = ["sessions:talk"]
  }, /conversation\.fork: sessions:talk is not listed/)
  finds(({ names }) => {
    names.methods["group.rename"].pluginPermission = ["records:write"]
  }, /group\.rename: a pluginPermission goes with/)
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
  finds(({ programs }) => programs.push("examples/new"), /examples\/new is not among/)
  finds(({ calls }) => calls.set("side-chat", new Set()), /side-chat calls nothing/)
})

test("[NAMES-006|test|two-sessions] a sign-in never keeps the word session", () => {
  finds(({ names }) => {
    names.methods["auth.session"].name = "sessions.get"
  }, /auth\.session said session before/)
  finds(({ names }) => {
    names.events["session.challenge"].name = "sessions.challenged"
  }, /session\.challenge said session before/)
  finds(({ names }) => {
    names.types.SessionCloseReason = "SessionEndReason"
  }, /type SessionCloseReason said session/)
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

test("[NAMES-004|test|reading-policies] conditions come from permits and forbids alike", () => {
  const permit = (action, grant) => `@id("${action}")
permit (principal, action == Nessa::Action::"${action}", resource)
when { principal.grants.contains({ action: "${grant}" }) };
`
  const forbid = `@id("not_on_sunday")
forbid (principal, action == Nessa::Action::"page.read", resource)
unless { context.day != "sunday" };
`
  const actions = policyIn(
    permit("page.list", "all") + permit("page.read", "all") + forbid,
  )
  assert.equal(actions["page.list"].held, "all")
  assert.equal(actions["page.read"].held, "all")
  assert.notEqual(actions["page.list"].conditions, actions["page.read"].conditions)
  assert.throws(
    () => policyIn(permit("a", "one") + permit("a", "two")),
    /with one and with two/,
  )
  assert.throws(() => pluginCallsIn('@id("app_call.x")\npermit ()'), /cannot read/)
  const handler =
    'admit_grant(state, session, "a.b")\n#[cfg(test)]\nmod tests { admit_grant(s, "c.d") }'
  assert.deepEqual(secondChecksIn({ "x.rs": handler }), { "x.rs": { "a.b": true } })
  assert.throws(() => pairedIn(""), /read_access\.rs/)
})
