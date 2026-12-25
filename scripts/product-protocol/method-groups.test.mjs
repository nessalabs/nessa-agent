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

test("[GROUPS-001|test|every-method-once] only signing in and following are internal", () => {
  const { internal } = groupsOf()
  assert.equal(internal[handshakeMethod], "handshake")
  for (const [method, use] of Object.entries(internal))
    if (method !== handshakeMethod) {
      assert.equal(use, "following")
      assert.match(method, /^follows\.|\.follow\w*$/)
    }
  const { groups } = groupsOf(({ methods }) => {
    for (const name of ["sessions.sendFollowUp", "sessions.listFollowers"])
      methods[name] = {}
  })
  assert.equal(groups.sessions.sendFollowUp, "sessions.sendFollowUp")
  assert.equal(groups.sessions.listFollowers, "sessions.listFollowers")
})

test("a plugin's calls are the methods that name a right, and every caller's", () => {
  const { groups, plugins, pluginFollows } = groupsOf()
  const open = Object.keys(manifest.methods).filter(
    (method) =>
      manifest.methods[method].right !== undefined ||
      manifest.methods[method].everyCaller,
  )
  assert.ok(open.length > 0)
  assert.deepEqual([...callsOf(plugins), ...callsOf(pluginFollows)].sort(), open.sort())
  for (const [group, actions] of Object.entries(plugins))
    for (const [action, method] of Object.entries(actions))
      assert.equal(groups[group][action], method)
})

test("[GROUPS-001|test|clash-refused] two methods cannot be one call", () => {
  assert.throws(
    () =>
      groupsOf(({ names }) => {
        names.nouns.grants = { ...names.nouns.shares }
      }),
    /would both be sharing\.listReceivedShares|would both be sharing/,
  )
  assert.throws(
    () => groupsOf(({ methods }) => (methods["nonsense"] = {})),
    /not a noun with a verb/,
  )
})

test("[GROUPS-001|test|right-needs-a-group] a right on an internal method is refused", () => {
  for (const method of [handshakeMethod, "follows.stop"])
    assert.throws(
      () => groupsOf(({ methods }) => (methods[method].right = "issues.read")),
      /no group has it/,
    )
})
