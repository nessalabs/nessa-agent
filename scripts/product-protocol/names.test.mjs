import assert from "node:assert/strict"
import test from "node:test"
import { callsIn, clientCall, namesProblems } from "./names.mjs"
import { namesInput, pairedIn, policyIn, secondChecksIn } from "./names-input.mjs"

const real = namesInput()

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
    manifest.methods["groups.merge"] = { params: null, grant: null }
  }, /method groups\.merge has no row/)
  finds(({ manifest }) => {
    manifest.events["groups.merged"] = "GroupView"
  }, /event groups\.merged has no row/)
})

test("[NAMES-001|test|row-left-over] a row for something gone is refused", () => {
  finds(
    ({ manifest }) => delete manifest.methods["groups.rename"],
    /method groups\.rename, which is gone/,
  )
  finds(
    ({ manifest }) => delete manifest.events["docs.changed"],
    /event docs\.changed, which is gone/,
  )
})

test("[NAMES-002|test|one-name-twice] two methods never get one client call", () => {
  finds(({ names }) => {
    names.methods["issues.get"].client = "issues.list"
  }, /client calls of .*would all be called issues\.list/)
})

const renamed = (list, before, after) => {
  list[after] = list[before]
  delete list[before]
}

const calledOtherwise =
  (before, after) =>
  ({ names, manifest }) => {
    renamed(names.methods, before, after)
    renamed(manifest.methods, before, after)
  }

test("[NAMES-003|test|unknown-words] a name is a listed noun and a listed verb", () => {
  finds(
    calledOtherwise("issues.get", "issues.fetch"),
    /issues\.fetch is not a listed noun with a listed verb/,
  )
  finds(calledOtherwise("issues.get", "issue.get"), /issue\.get is not a listed noun/)
  finds(({ names }) => {
    names.events["pairings.waitingChanged"].area = "desk"
  }, /event pairings\.waitingChanged is not a noun/)
  finds(({ names }) => (names.verbs.fetch = "Get."), /verb fetch is explained but/)
  finds(({ names, manifest }) => {
    renamed(names.events, "pairings.waitingChanged", "pairings.change")
    renamed(manifest.events, "pairings.waitingChanged", "pairings.change")
  }, /pairings\.change is not a noun and something that happened/)
})

test("[NAMES-003|test|area-and-client] the area and the client call follow the name", () => {
  finds(({ names }) => {
    names.methods["issues.get"].area = "desk"
  }, /issues\.get belongs to work, not desk/)
  finds(({ names }) => {
    names.methods["groups.rename"].client = "organization.rename"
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
  finds(({ definitions, manifest }) => {
    delete definitions[manifest.methods["sessions.list"].result].properties.items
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
  finds(({ definitions }) => {
    definitions.ConversationView = { type: "object" }
  }, /type ConversationView keeps/)
  finds(({ definitions }) => definitions.TabKind.enum.push("chat"), /TabKind chat keeps/)
  finds(
    ({ definitions }) => definitions.IssueActor.properties.kind.enum.push("thread"),
    /value IssueActor\.kind thread keeps/,
  )
})

test("[NAMES-003|test|one-spelling] guards, pages and moments are spelled one way", () => {
  const spelled = (type, before, after, problem) =>
    finds(
      ({ definitions }) => renamed(definitions[type].properties, before, after),
      problem,
    )
  spelled(
    "GroupsRenameParams",
    "ifRevision",
    "revision",
    /GroupsRenameParams\.revision: a guard is called if/,
  )
  spelled(
    "GroupsRenameParams",
    "ifRevision",
    "expectedRevision",
    /GroupsRenameParams\.expectedRevision: a guard is if/,
  )
  spelled(
    "SessionsListAllParams",
    "after",
    "cursor",
    /SessionsListAllParams\.cursor: a guard is if/,
  )
  spelled(
    "SessionsListAllResult",
    "next",
    "cursor",
    /SessionsListAllResult\.cursor: an answer goes on/,
  )
  spelled(
    "ConnectionChallenge",
    "expiresAtSeconds",
    "expiresAt",
    /ConnectionChallenge\.expiresAt: a moment ends in/,
  )
  spelled(
    "ConnectionChallenge",
    "expiresAtSeconds",
    "expiresAtMs",
    /ConnectionChallenge\.expiresAtMs is in seconds/,
  )
  finds(({ definitions }) => {
    definitions.GroupsRenameParams.properties.pageSize = { type: "integer" }
  }, /GroupsRenameParams\.pageSize: a guard is if/)
  finds(({ names }) => {
    names.notGuards["GroupsRenameParams.ifRevision"] = "No reason."
  }, /GroupsRenameParams\.ifRevision: a guard is called if/)
})

test("[NAMES-003|test|earlier-request] a read doesn't call another request its own", () => {
  finds(({ definitions }) => {
    renamed(definitions.SessionsGetReceiptParams.properties, "ofRequestId", "requestId")
  }, /sessions\.getReceipt: a read names an earlier request ofRequestId/)
  finds(({ names }) => {
    names.ownRequestIds["sessions.send"] = "It sends."
  }, /sessions\.send: a read names/)
})

test("[NAMES-004|test|right-fits] a permission is about the thing and what is done to it", () => {
  const permission = (method, name, problem) =>
    finds(({ names }) => {
      names.methods[method].permission = name
    }, problem)
  permission("sessions.send", "sessions.read", /sessions.read for sessions\.send/)
  permission("sessions.get", "sessions.write", /sessions.write for sessions\.get/)
  permission("sessions.send", "projects.write", /projects.write is not about/)
  permission("sessions.send", "sessions.talk", /sessions.talk is not a listed/)
  permission("sessions.send", null, /exactly when it has a grant/)
  finds(({ names }) => {
    names.unexpectedRights["sessions.send"] = "No reason."
  }, /unexpectedRights says why, or goes/)
  finds(({ names }) => {
    names.permissions["sessions.talk"] = { means: "Talk.", holder: "read" }
  }, /permission sessions.talk has no method/)
})

test("[NAMES-004|test|no-wider-holder] a permission stands for one decision of today's policy", () => {
  finds(({ names }) => {
    names.methods["sessions.get"].permission = "sessions.history"
  }, /sessions\.get: sessions.history is not what the method asks for, sessions\.read/)
  finds(({ manifest }) => {
    manifest.methods["sessions.send"].grant = "issues.change"
  }, /sessions\.send: sessions.change is not what the method asks for, issues\.change/)
  finds(({ policy }) => delete policy["pages.share"], /never permits pages\.share/)
  finds(({ names }) => {
    names.secondChecks["second_right.rs"]["artifacts.change"] = "artifacts.burn"
  }, /secondChecks second_right\.rs: artifacts.burn/)
  finds(({ secondChecks }) => {
    secondChecks["issues.rs"] = { "owner.surface": true }
  }, /second check issues\.rs owner\.surface has no row/)
  finds(
    ({ paired }) => paired.reads.delete("grants.follow"),
    /paired read grants\.follow/,
  )
  finds(({ paired }) => paired.commands.add("issues.get"), /paired command issues\.get/)
  finds(({ names }) => {
    names.paired.permission = "sessions.peek"
  }, /paired: sessions.peek is not listed/)
})

test("[NAMES-004|test|policy-actions] every action of the policy has a row", () => {
  finds(
    ({ policyActions }) => policyActions.push("page.burn"),
    /policy action page\.burn/,
  )
  finds(({ names }) => {
    names.policyChecks["page.burn"] = "pages.burn"
  }, /policy action page\.burn is gone/)
})

test("[NAMES-005|test|plugin-rights] the table and the manifest agree on plugins", () => {
  finds((input) => {
    input.manifest.methods["groups.rename"].right = "projects.change"
  }, /groups\.rename: its right is projects\.change, not null/)
  finds((input) => {
    input.manifest.methods["sessions.send"].right = "sessions.read"
  }, /sessions\.send: its right is sessions\.read/)
  finds(({ names }) => {
    names.methods["sessions.send"].right = "issues.change"
  }, /issues\.change and sessions\.change name two groups/)
  finds(({ names }) => {
    names.methods["sessions.send"].right = "sessions.read"
  }, /sessions\.read beside sessions\.change; rightsApart/)
  finds(({ names }) => {
    names.methods["sessions.send"].right = "sessions.send"
  }, /sessions\.send is not a right/)
})

test("[NAMES-005|test|own-callers] what our plugins and examples call is marked", () => {
  finds(
    ({ calls }) => calls.get("experiments").add("issues.get"),
    /issues\.get: is called/,
  )
  finds(
    ({ calls }) => calls.get("student-workspace").add("groups.rename"),
    /which plugins cannot/,
  )
  finds(({ programs }) => programs.push("examples/new"), /examples\/new is not among/)
  finds(
    ({ calls }) => calls.set("student-workspace", new Set()),
    /student-workspace calls nothing/,
  )
})

test("[NAMES-005|test|reading-sources] calls are read, and an unknown one is not skipped", () => {
  const methods = new Set(["issues.get", "sessions.create"])
  const flat = { createThread: ["sessions.create"] }
  const byTopic = {
    "issues.get": "issues.get",
    "sessions.create": "sessions.create",
    "sessions.delete": "sessions.delete",
  }
  const read = (source) => [...callsIn(source, methods, flat, byTopic)]
  assert.deepEqual(read('call("issues.get"); x("a.b")'), ["issues.get"])
  assert.deepEqual(read("nessa.open(chat)"), ["window.show"])
  assert.deepEqual(read("client.issues.get(); client.close()"), ["issues.get"])
  assert.deepEqual(read("client.sessions.create({})"), ["sessions.create"])
  assert.deepEqual(read("const { sessions } = client; sessions.create({})"), [
    "sessions.create",
  ])
  assert.throws(() => read("client.sessions.fetch()"), /sessions\.fetch/)
  assert.deepEqual(read("client.createThread()"), ["sessions.create"])
  assert.deepEqual(read("let{issues:n}=e.client;n.get();n.bind()"), ["issues.get"])
  assert.deepEqual(
    read("{let{sessions:n}=e.client;n.create()}{let n=new Set;n.delete()}"),
    ["sessions.create"],
  )
  assert.deepEqual(read("e.open({kind:`chat`})"), ["window.show"])
  assert.throws(() => read("const { other } = client"), /other/)
  assert.throws(() => read("const { issues } = client; issues.other()"), /issues/)
  assert.throws(() => read("client.other()"), /client\.other/)
  assert.throws(() => read("client.issue.other()"), /issue\.other/)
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
  const handler =
    'admit_grant(state, session, "a.b")\n#[cfg(test)]\nmod tests { admit_grant(s, "c.d") }'
  assert.deepEqual(secondChecksIn({ "x.rs": handler }), { "x.rs": { "a.b": true } })
  assert.throws(() => pairedIn(""), /read_access\.rs/)
})
