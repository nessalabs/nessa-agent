import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { test } from "node:test"
import { errorEnumsByMethod } from "./method-errors.mjs"
import {
  methodTypeName,
  rustMethodTypes,
  sharedErrorEntries,
  typescriptMethodRows,
  typescriptSharedErrors,
} from "./method-types.mjs"
import { shapeAreas, placedByHand, SHARED } from "./areas.mjs"
import { clientAreaSource } from "./outputs.mjs"
import { publishedMethodTypes, publishedTsMethodMap } from "./published-contract.mjs"

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8")
const { methods, events, sharedErrors } = JSON.parse(
  read("protocol/product/manifest.json"),
)
const { $defs } = JSON.parse(read("protocol/product/v1.json"))
const { methods: facts, errorDetails } = JSON.parse(
  read("protocol/product/method-facts.json"),
)
const names = Object.keys(methods)
const table = JSON.parse(read("protocol/product/names.json"))
const areas = shapeAreas({
  defs: $defs,
  methods,
  events,
  names: table,
  errorEnums: errorEnumsByMethod(names, $defs),
  errorDetails,
  declared: placedByHand(JSON.parse(read("protocol/product/areas.json")).shapes, "shape"),
})

const published = [
  ...publishedMethodTypes().matchAll(
    /pub struct (\w+);\nimpl Method for (\w+) \{\n([\s\S]*?)\n\}/g,
  ),
].map(([, struct, target, body]) => {
  const field = (pattern) => body.match(pattern)?.[1]
  return {
    struct,
    target,
    name: field(/const NAME: &'static str = "([^"]+)";/),
    changes: field(/const CHANGES: bool = (\w+);/) === "true",
    lane: field(/const LANE: ProductLane = ProductLane::(\w+);/),
    grant: field(/const GRANT: Option<&'static str> = (?:None|Some\("([^"]+)"\));/),
    params: field(/type Params = ([\w:]+);/),
    answer: field(/type Answer = ([\w:]+);/),
    error: field(/type Error = ([\w:]+);/),
  }
})

const shape = (name) =>
  `${areas[name] === SHARED ? "nessa_product_values::" : ""}shapes::${name}`

test("[CONTRACT-001|test|every-method-once] each manifest method has one type with its declaration", () => {
  assert.deepEqual(published.map(({ name }) => name).sort(), [...names].sort())
  for (const method of published) {
    const spec = methods[method.name]
    assert.equal(method.struct, methodTypeName(method.name))
    assert.equal(method.target, method.struct)
    assert.equal(method.lane, methodTypeName(spec.lane))
    assert.equal(method.grant ?? null, spec.grant)
    assert.equal(method.params, spec.params === null ? "NoParams" : shape(spec.params))
    if (typeof spec.result === "string") assert.equal(method.answer, shape(spec.result))
    if (Array.isArray(spec.result)) {
      assert.equal(method.answer, `${method.struct}Answer`)
      const union = publishedMethodTypes().match(
        new RegExp(
          `#\\[serde\\(untagged\\)\\]\\npub enum ${method.answer} \\{([^}]*)\\}`,
        ),
      )
      assert.deepEqual(
        [...union[1].matchAll(/(\w+)\(([\w:]+)\)/g)].map(([, option, type]) => [
          option,
          type,
        ]),
        spec.result.map((option) => [option, shape(option)]),
      )
    }
  }
})

test("[CONTRACT-001|test|one-of-several-answers] several answers become one untagged type", () => {
  const rust = rustMethodTypes({
    methods: {
      "a.b": { params: null, result: ["One", "Two"], lane: "requests", grant: null },
    },
    facts: { "a.b": { changes: false } },
    enums: { "a.b": [] },
    errorDetails: {},
    path: (name) => `dto::${name}`,
  })
  assert.match(
    rust,
    /#\[serde\(untagged\)\]\npub enum ABAnswer \{ One\(dto::One\),Two\(dto::Two\) \}/,
  )
  assert.match(rust, /type Answer = ABAnswer;/)
})

test("[CONTRACT-006|test|as-the-table-says] a method type changes something when its row says so", () => {
  for (const { name, changes } of published)
    assert.equal(changes, facts[name].changes, name)
})

test("[CONTRACT-007|test|every-method-in-the-client] the client map names every method with its shapes", () => {
  const map = publishedTsMethodMap()
  const rows = [
    ...map.matchAll(
      /^  "([^"]+)": \{\s*params: ([^;\n]+)[;\n]\s*result: ([^;\n}]+?)(?:[;\n]\s*errors:[^}]*?)?\s*\}?$/gm,
    ),
  ]
  assert.deepEqual(rows.map(([, name]) => name).sort(), [...names].sort())
  for (const [, name, params, result] of rows) {
    const spec = methods[name]
    const shown = params.match(/^Omit<(\w+), "requestId">$/)?.[1] ?? params
    assert.equal(shown, spec.params ?? "Record<string, never>", name)
    assert.equal(result, [spec.result].flat().join(" | "), name)
  }
  assert.match(
    typescriptMethodRows(
      { "a.b": { params: null, result: "AResult" } },
      { "a.b": {} },
    ).join("\n"),
    /"a\.b": \{ params: Record<string, never>; result: AResult \}/,
  )
})

const enums = { AErrorCode: { enum: ["a"] }, BErrorCode: { enum: ["b"] }, Shape: {} }

test("[CONTRACT-008|test|the-closest-entry-wins] the most specific entry names the errors", () => {
  assert.deepEqual(
    errorEnumsByMethod(["a.x", "a.y", "ab.z"], enums, {
      AErrorCode: ["a."],
      BErrorCode: ["a.y"],
    }),
    { "a.x": ["AErrorCode"], "a.y": ["BErrorCode"], "ab.z": [] },
  )
  const several = { AErrorCode: ["a.x"], BErrorCode: ["a.x"] }
  assert.deepEqual(errorEnumsByMethod(["a.x"], enums, several), {
    "a.x": ["AErrorCode", "BErrorCode"],
  })
  const unlisted = () =>
    rustMethodTypes({
      methods: {
        "a.x": { params: null, result: "AResult", lane: "requests", grant: null },
      },
      facts: { "a.x": { changes: false } },
      enums: errorEnumsByMethod(["a.x"], enums, several),
      errorDetails: {},
      path: (name) => name,
    })
  assert.throws(unlisted, /several enums, so list its errors/)
  const expected = errorEnumsByMethod(names, $defs)
  for (const { name, error } of published.filter((method) => !facts[method.name].errors))
    assert.equal(error.split("::").at(-1), expected[name][0] ?? "UnlistedCode", name)
  assert.deepEqual(expected["groups.rename"], ["GroupErrorCode"])
  assert.deepEqual(expected["organization.setPolicy"], ["OrganizationPolicyErrorCode"])
  assert.deepEqual(expected["plugins.install"], ["PluginErrorCode"])
  assert.deepEqual(expected["issues.create"], ["IssueErrorCode"])
  assert.deepEqual(expected["agents.list"], ["AgentRuntimeCommandErrorCode"])
  assert.deepEqual(expected["plugins.listTrusted"], [])
  assert.deepEqual(expected["machines.getOverview"], [])
})

const UNLISTED_METHODS = 7

test("[CONTRACT-010|test|no-enum-is-lost] a method keeps the error type it has", () => {
  const unlisted = published.filter(({ error }) => error === "UnlistedCode").length
  assert.ok(
    unlisted <= UNLISTED_METHODS,
    `${unlisted} methods have UnlistedCode; list the errors of the new one`,
  )
  assert.equal(
    unlisted,
    UNLISTED_METHODS,
    `only ${unlisted} methods have UnlistedCode now; lower UNLISTED_METHODS`,
  )
})

test("[CONTRACT-008|test|a-stale-entry-is-refused] an entry must name an enum and a method", () => {
  const refuses = (table, reason) =>
    assert.throws(() => errorEnumsByMethod(["a.x"], enums, table), reason)
  refuses({ Gone: ["a.x"] }, /not an enum/)
  refuses({ Shape: ["a.x"] }, /not an enum/)
  refuses({ AErrorCode: ["b."] }, /covers no manifest method/)
  refuses({ AErrorCode: ["a.x", "a.x"] }, /twice/)
})

test("[CONTRACT-004|test|todays-spelling] the client lists each spelling once", () => {
  assert.match(
    typescriptSharedErrors([
      { name: "busy", code: "full", meaning: "Later." },
      { name: "away", code: "full", meaning: "Later." },
      { name: "gone", code: "gone", meaning: "Gone." },
    ]),
    /sharedRefusals = \["full","gone"\] as const/,
  )
  const listed = read(`${clientAreaSource(SHARED)}/methods.ts`).match(
    /sharedRefusals = \[([^\]]*)\] as const/,
  )[1]
  assert.deepEqual(
    [...listed.matchAll(/"(\w+)"/g)].map(([, code]) => code),
    [...new Set(sharedErrorEntries(sharedErrors).map(({ code }) => code))],
  )
})

test("[CONTRACT-004|test|a-bad-declaration-is-refused] a shared refusal has a name, a meaning and no more", () => {
  assert.deepEqual(
    sharedErrorEntries({
      busy: { meaning: "Later.", wire: "full" },
      gone: { meaning: "Gone." },
    }),
    [
      { name: "busy", code: "full", meaning: "Later." },
      { name: "gone", code: "gone", meaning: "Gone." },
    ],
  )
  for (const [declared, reason] of [
    [undefined, /must be an object/],
    [{}, /is empty/],
    [{ busy: "Later." }, /must be \{ meaning, wire\? \}/],
    [{ busy: { meaning: "Later.", more: 1 } }, /unknown field more/],
    [{ Busy: { meaning: "Later." } }, /lower_snake_case/],
    [{ busy: { meaning: "Later.", wire: "Too full" } }, /lower_snake_case/],
    [{ busy: { meaning: " " } }, /what it means/],
    [{ busy: { meaning: "a\nb" } }, /what it means/],
  ])
    assert.throws(() => sharedErrorEntries(declared), reason)
})

test("a part of the followed list holds as many chats as the list itself", () => {
  const most = $defs.SessionsListResult.properties.items.maxItems
  assert.ok(most > 0)
  for (const [type, field] of [
    ["SessionsLive", "sessions"],
    ["SessionsShared", "sessions"],
    ["SessionsListFollowed", "rows"],
  ])
    assert.equal($defs[type].properties[field].maxItems, most, `${type}.${field}`)
})
