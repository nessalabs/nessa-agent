import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { test } from "node:test"
import { errorEnumByMethod } from "./method-errors.mjs"
import {
  methodChanges,
  methodTypeName,
  rustMethodTypes,
  sharedErrorEntries,
  typescriptMethodMap,
  typescriptSharedErrors,
} from "./method-types.mjs"
import { productOutputs } from "./outputs.mjs"

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8")
const { methods, sharedErrors } = JSON.parse(read("protocol/product/manifest.json"))
const { $defs } = JSON.parse(read("protocol/product/v1.json"))
const hints = JSON.parse(read("protocol/product/surface-hints.json"))
const names = Object.keys(methods)

const published = [
  ...read(productOutputs.rustMethods).matchAll(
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

const shape = (name) => $defs[name]["x-rust-type"] ?? `dto::${name}`

test("[CONTRACT-001|test|every-method-once] each manifest method has one type with its declaration", () => {
  assert.deepEqual(
    published.map(({ name }) => name),
    names,
  )
  for (const method of published) {
    const spec = methods[method.name]
    assert.equal(method.struct, methodTypeName(method.name))
    assert.equal(method.target, method.struct)
    assert.equal(method.lane, methodTypeName(spec.lane))
    assert.equal(method.grant ?? null, spec.grant)
    assert.equal(method.params, spec.params === null ? "NoParams" : shape(spec.params))
    if (typeof spec.result === "string") assert.equal(method.answer, shape(spec.result))
    if (spec.result === null) assert.equal(method.answer, "Value")
    if (Array.isArray(spec.result)) {
      assert.equal(method.answer, `${method.struct}Answer`)
      const union = read(productOutputs.rustMethods).match(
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
    hints: {},
    defs: Object.fromEntries(
      Object.entries($defs).filter(([, def]) => Array.isArray(def.enum)),
    ),
    sharedEnums: new Set(),
    externalTypes: { Two: "other::Two" },
    errorTable: {},
  })
  assert.match(
    rust,
    /#\[serde\(untagged\)\]\npub enum ABAnswer \{ One\(dto::One\),Two\(other::Two\) \}/,
  )
  assert.match(rust, /type Answer = ABAnswer;/)
})

test("[CONTRACT-006|test|only-declared-reads-change-nothing] a method without a read-only hint changes", () => {
  assert.deepEqual(
    methodChanges(["a.read", "a.write", "a.hidden"], {
      "a.read": { readOnly: true },
      "a.write": { readOnly: false },
    }),
    { "a.read": false, "a.write": true, "a.hidden": true },
  )
  for (const { name, changes } of published)
    assert.equal(changes, hints[name]?.readOnly !== true, name)
})

test("[CONTRACT-007|test|every-method-in-the-client] the client map names every method with its shapes", () => {
  const map = read(productOutputs.methodMap)
  const rows = [
    ...map.matchAll(
      /^  "([^"]+)": \{\s*params: ([^;\n]+)[;\n]\s*result: ([^\n}]+?)\s*\}?$/gm,
    ),
  ]
  assert.deepEqual(
    rows.map(([, name]) => name),
    names,
  )
  for (const [, name, params, result] of rows) {
    const spec = methods[name]
    assert.equal(params, spec.params ?? "Record<string, never>", name)
    assert.equal(
      result,
      spec.result === null ? "unknown" : [spec.result].flat().join(" | "),
      name,
    )
  }
  assert.match(
    typescriptMethodMap({ "a.b": { params: null, result: null } }),
    /"a\.b": \{ params: Record<string, never>; result: unknown \}/,
  )
})

const enums = { AErrorCode: { enum: ["a"] }, BErrorCode: { enum: ["b"] }, Shape: {} }

test("[CONTRACT-008|test|the-closest-entry-wins] the most specific entry names the errors", () => {
  assert.deepEqual(
    errorEnumByMethod(["a.x", "a.y", "ab.z"], enums, {
      AErrorCode: ["a."],
      BErrorCode: ["a.y"],
    }),
    { "a.x": "AErrorCode", "a.y": "BErrorCode", "ab.z": null },
  )
  const expected = errorEnumByMethod(names, $defs)
  for (const { name, error } of published)
    assert.equal(error.split("::").at(-1), expected[name] ?? "UnlistedCode", name)
  assert.equal(expected["group.rename"], "GroupErrorCode")
  assert.equal(expected["org.policy.set"], "OrgPolicyErrorCode")
  assert.equal(expected["apps.install"], "AppsErrorCode")
  assert.equal(expected["issue.create"], "IssueErrorCode")
  assert.equal(expected["issue.page"], null)
  assert.equal(expected["apps.trusted"], null)
  assert.equal(expected["boat.save"], null)
})

const UNLISTED_METHODS = 182

test("[CONTRACT-010|test|the-count-only-falls] no method is added without listed errors", () => {
  const unlisted = published.filter(({ error }) => error === "UnlistedCode")
  assert.ok(
    unlisted.length <= UNLISTED_METHODS,
    `${unlisted.length} methods have unlisted errors; name the new method's error enum in method-errors.mjs`,
  )
  assert.equal(
    unlisted.length,
    UNLISTED_METHODS,
    `only ${unlisted.length} methods have unlisted errors now; lower UNLISTED_METHODS`,
  )
})

test("[CONTRACT-008|test|a-stale-entry-is-refused] an entry must name an enum and a method", () => {
  const refuses = (table, reason) =>
    assert.throws(() => errorEnumByMethod(["a.x"], enums, table), reason)
  refuses({ Gone: ["a.x"] }, /not an enum/)
  refuses({ Shape: ["a.x"] }, /not an enum/)
  refuses({ AErrorCode: ["b."] }, /covers no manifest method/)
  refuses({ AErrorCode: ["a.x"], BErrorCode: ["a.x"] }, /twice/)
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
  const listed = read(productOutputs.methodMap).match(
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
