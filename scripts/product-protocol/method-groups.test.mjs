import assert from "node:assert/strict"
import test from "node:test"
import { methodGroups } from "./method-groups.mjs"
import { namesInput } from "./names-input.mjs"

const { names, manifest } = namesInput()
const { handshakeMethod } = manifest

const groupsOf = (change = () => {}) => {
  const input = structuredClone({ methods: manifest.methods, handshakeMethod, names })
  change(input)
  return methodGroups(input)
}
const callsOf = (groups) =>
  Object.values(groups).flatMap((actions) => Object.values(actions))

test("[GROUPS-001|test|every-method-once] every method is one call or internal", () => {
  const { groups, internal } = groupsOf()
  assert.deepEqual(
    [...callsOf(groups), ...Object.keys(internal)].sort(),
    Object.keys(manifest.methods).sort(),
  )
  for (const [group, actions] of Object.entries(groups))
    for (const [action, method] of Object.entries(actions))
      assert.equal(`${group}.${action}`, names.methods[method].client)
})

test("[GROUPS-001|test|every-method-once] the names of after the rename give the same calls", () => {
  const { groups } = groupsOf()
  const renamed = methodGroups({
    methods: Object.fromEntries(
      Object.entries(manifest.methods).map(([method, row]) => [
        names.methods[method].name,
        row,
      ]),
    ),
    handshakeMethod: names.methods[handshakeMethod].name,
    names: { ...names, methods: {} },
  }).groups
  const actions = (all) =>
    Object.entries(all).map(([group, calls]) => [group, Object.keys(calls)])
  assert.deepEqual(actions(renamed), actions(groups))
})

test("[GROUPS-001|test|every-method-once] only signing in and following are internal", () => {
  const { internal } = groupsOf()
  assert.equal(internal[handshakeMethod], "handshake")
  for (const [method, use] of Object.entries(internal))
    if (method !== handshakeMethod && method !== "grants.page") {
      assert.equal(use, "following")
      assert.match(method, /^follows\.|\.((un)?subscribe(List|Events)?|follow\w*)$/)
    }
  const { groups } = groupsOf(({ methods, names }) => {
    for (const name of ["sessions.sendFollowUp", "sessions.listFollowers"]) {
      methods[name] = {}
      names.methods[name] = { name }
    }
  })
  assert.equal(groups.sessions.sendFollowUp, "sessions.sendFollowUp")
  assert.equal(groups.sessions.listFollowers, "sessions.listFollowers")
})

test("a plugin's calls are the methods that name a right", () => {
  const { groups, plugins } = groupsOf()
  const open = Object.keys(manifest.methods).filter(
    (method) => manifest.methods[method].right !== undefined,
  )
  assert.ok(open.length > 0)
  assert.deepEqual(callsOf(plugins).sort(), open.sort())
  for (const [group, actions] of Object.entries(plugins))
    for (const [action, method] of Object.entries(actions))
      assert.equal(groups[group][action], method)
})

test("[GROUPS-001|test|clash-refused] two methods cannot be one call", () => {
  assert.throws(
    () =>
      groupsOf(({ names }) => {
        names.methods["conversation.read"].name = names.methods["conversation.send"].name
      }),
    /would both be sessions\.send/,
  )
  assert.throws(
    () => groupsOf(({ methods }) => (methods["nonsense"] = {})),
    /not a noun with a verb/,
  )
})

test("[GROUPS-001|test|right-needs-a-group] a right on an internal method is refused", () => {
  for (const method of [handshakeMethod, "issue.subscribe"])
    assert.throws(
      () => groupsOf(({ methods }) => (methods[method].right = "issues.read")),
      /no group has it/,
    )
})
