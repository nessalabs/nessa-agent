import assert from "node:assert/strict"
import { existsSync, readFileSync } from "node:fs"
import { test } from "node:test"
import { errorEnumByMethod } from "./method-errors.mjs"
import {
  changesWithoutRequestId,
  methodFacts,
  neverGivenCodes,
  typescriptMethodRules,
  withoutListedErrors,
} from "./method-facts.mjs"
import {
  rustMethodTypes,
  sharedErrorEntries,
  sharedErrorFields,
} from "./method-types.mjs"
import { productOutputs } from "./outputs.mjs"

const at = (path) => new URL(`../../${path}`, import.meta.url)
const read = (path) => readFileSync(at(path), "utf8")
const json = (path) => JSON.parse(read(`protocol/product/${path}`))
const table = json("method-facts.json").methods
const sharedErrors = sharedErrorEntries(json("manifest.json").sharedErrors)
const methods = json("manifest.json").methods
const defs = json("v1.json").$defs
const real = {
  facts: table,
  methods,
  defs,
  errorEnums: errorEnumByMethod(Object.keys(methods), defs),
  hints: json("surface-hints.json"),
  names: json("names.json"),
  sharedErrors,
}
const facts = methodFacts(real)

const METHODS_WITHOUT_LISTED_ERRORS = 419
const CHANGES_WITHOUT_REQUEST_ID = 171

const small = (fact, { hint, name = "things.rename", requestId = {} } = {}) =>
  methodFacts({
    sharedErrors: [],
    errorEnums: {},
    facts: { "a.b": fact },
    methods: { "a.b": { params: "P" } },
    defs: {
      P: {
        properties: {
          revision: { type: "integer" },
          digest: { type: "string" },
          thingId: {},
          requestId,
          note: {},
        },
        required: ["revision", "digest", "thingId", "requestId"],
      },
    },
    hints: hint === undefined ? {} : { "a.b": { readOnly: hint } },
    names: {
      methods: { "a.b": { name } },
      fields: { P: { revision: "ifRevision", digest: "ifRevision" } },
    },
  })

test("[CONTRACT-011|test|every-method-has-a-row] a method without a row, or a row without a method, is refused", () => {
  assert.deepEqual(Object.keys(facts), Object.keys(real.methods))
  const { "group.rename": gone, ...rest } = table
  assert.ok(gone)
  assert.throws(
    () => methodFacts({ ...real, facts: rest }),
    /group\.rename has no row in protocol\/product\/method-facts\.json/,
  )
  assert.throws(
    () => methodFacts({ ...real, facts: { ...table, "a.b": gone } }),
    /a\.b, which is not a manifest method/,
  )
})

test("[CONTRACT-006|test|reads-change-nothing] what is offered as read-only changes nothing", () => {
  for (const [method, { changes }] of Object.entries(facts))
    if (real.hints[method]?.readOnly) assert.equal(changes, false, method)
  assert.throws(
    () => small({ changes: true, repeat: "once" }, { hint: true }),
    /surface hints call it read-only/,
  )
  assert.deepEqual(small({ changes: false, repeat: "safe" }, { hint: false }), {
    "a.b": { changes: false, repeat: "safe", requestId: false },
  })
  assert.throws(() => small({ changes: false, repeat: "once" }), /safe to repeat/)
  assert.throws(
    () => small({ changes: false, repeat: "safe", guard: "revision" }),
    /for no other reason/,
  )
})

test("[CONTRACT-012|test|safe-for-a-reason] a change is safe only for a required guard or an ending", () => {
  const change = (fact, name) =>
    small({ changes: true, repeat: "safe", ...fact }, { name })
  assert.equal(change({ guard: "revision" })["a.b"].repeat, "safe")
  assert.equal(change({ ends: "thingId" }, "things.delete")["a.b"].repeat, "safe")
  assert.equal(change({ ends: "thingId" }, "calls.endCall")["a.b"].repeat, "safe")
  assert.throws(() => change({}), /for its guard or for what it ends/)
  assert.throws(() => change({ guard: "revision", ends: "thingId" }), /for its guard or/)
  assert.throws(() => change({ proofs: ["crates/a.rs::b"] }), /for its guard or/)
  assert.throws(() => change({ guard: "note" }), /not a required param/)
  assert.throws(() => change({ guard: "thingId" }), /not a revision guard/)
  assert.throws(() => change({ guard: "digest" }), /can come back/)
  assert.throws(() => change({ ends: "thingId" }), /does not end anything/)
  assert.throws(() => change({ ends: "thingId" }, "things.removed"), /does not end/)
})

test("[CONTRACT-013|test|remembered-is-proven] a remembered method names a test that is there", () => {
  const change = (fact) => small({ changes: true, repeat: "remembered", ...fact })
  assert.equal(change({ proofs: ["crates/a/b.rs::c"] })["a.b"].repeat, "remembered")
  assert.throws(() => change({}), /names the tests that prove it/)
  assert.throws(
    () => change({ proofs: ["crates/a.rs::b", "a.rs"] }),
    /names the tests that prove it/,
  )
  assert.throws(
    () =>
      methodFacts({
        ...real,
        facts: {
          ...table,
          "group.rename": {
            changes: true,
            repeat: "remembered",
            proofs: ["crates/a/b.rs::c"],
          },
        },
      }),
    /needs a requestId/,
  )
  assert.throws(() => change({ proofs: [] }), /names the tests that prove it/)
  const proven = Object.entries(table).flatMap(([method, { proofs = [] }]) =>
    proofs.map((proof) => [method, proof]),
  )
  assert.ok(proven.length > 0)
  for (const [method, proof] of proven) {
    const [path, name] = proof.split("::")
    assert.ok(existsSync(at(path)), `${method}: ${path}`)
    assert.match(
      read(path),
      new RegExp(`#\\[(tokio::)?test[^\\]]*\\]\\s*(async )?fn ${name}\\(`),
      `${method}: ${proof}`,
    )
  }
})

test("[CONTRACT-011|test|unknown-words] a row says only what the table knows", () => {
  assert.throws(
    () => small({ changes: true, repeat: "once", why: "x" }),
    /unknown field why/,
  )
  assert.throws(() => small({ changes: "yes", repeat: "once" }), /true or false/)
  assert.throws(() => small({ changes: true, repeat: "maybe" }), /must be one of/)
  assert.throws(() => small({ changes: true, repeat: "once", guard: "revision" }), /once/)
})

test("[CONTRACT-014|test|the-count-only-falls] a new change takes a request id", () => {
  const without = changesWithoutRequestId(facts).length
  assert.ok(
    without <= CHANGES_WITHOUT_REQUEST_ID,
    `${without} changing methods take no requestId; give the new one a requestId`,
  )
  assert.equal(
    without,
    CHANGES_WITHOUT_REQUEST_ID,
    `only ${without} changing methods take no requestId now; lower CHANGES_WITHOUT_REQUEST_ID`,
  )
})

test("[CONTRACT-015|test|missing-means-careful] the client's table leaves out only the careful default", () => {
  const { productMethodRules } = parsed(read(productOutputs.methodRules))
  const careful = { changes: true, repeat: "once", requestId: false }
  for (const [method, rule] of Object.entries(facts))
    assert.deepEqual(productMethodRules[method] ?? careful, rule, method)
  assert.equal(Object.hasOwn(productMethodRules, "github.addComment"), false)
  assert.doesNotMatch(typescriptMethodRules({ "a.b": careful }), /"a\.b"/)
  assert.match(
    typescriptMethodRules({ "a.b": { ...careful, requestId: true } }),
    /"a\.b": \{"changes":true,"repeat":"once","requestId":true\}/,
  )
  assert.match(
    typescriptMethodRules({ "a.b": { ...careful, errors: ["c"] } }),
    /"a\.b": \{.*"errors":\["c"\]\}/,
  )
})

test("[CONTRACT-016|test|only-a-changes-own-id] only the id of the call itself leaves the client's params", () => {
  const map = read(productOutputs.methodMap)
  const params = (method) =>
    map.match(
      new RegExp(`"${method.replaceAll(".", "\\.")}": \\{\\s*params: ([^\\n;]+)`),
    )[1]
  assert.equal(params("conversation.send"), 'Omit<ConversationSendParams, "requestId">')
  assert.equal(params("conversation.receipt"), "ConversationReceiptParams")
  assert.equal(params("group.rename"), "GroupRenameParams")
  assert.equal(
    params("conversation.webhook.reset"),
    real.methods["conversation.webhook.reset"].params,
  )
  const flagged = [...map.matchAll(/^ {2}"([^"]+)": \{([^}]*)\}/gm)]
    .filter(([, , body]) => /requestId: true/.test(body))
    .map(([, method]) => method)
  assert.deepEqual(
    flagged,
    Object.keys(facts).filter((method) => facts[method].requestId),
  )
  const once = { changes: true, repeat: "once" }
  const issued = { requestId: { pattern: "^x$" } }
  assert.throws(() => small(once, issued), /say with requestIdOf what it names/)
  const named = { ...once, requestIdOf: "a capture" }
  assert.equal(small(named, issued)["a.b"].requestId, false)
  assert.equal(small(once)["a.b"].requestId, true)
  assert.throws(() => small({ ...named, requestIdOf: "" }), /what its requestId names/)
  assert.throws(
    () => small({ changes: false, repeat: "safe", requestIdOf: "a" }),
    /for a change/,
  )
  assert.throws(
    () => small({ ...named, repeat: "remembered", proofs: ["crates/a/b.rs::c"] }),
    /of its own call/,
  )
})

test("[CONTRACT-018|test|only-its-own-codes] a method lists codes of its handler that no other method shares", () => {
  const change = (errors) =>
    methodFacts({
      ...real,
      facts: { ...table, "group.rename": { ...table["group.rename"], errors } },
    })
  assert.deepEqual(change(["group_not_found"])["group.rename"].errors, [
    "group_not_found",
  ])
  assert.throws(() => change(["revision_conflict"]), /any method may give/)
  assert.throws(() => change(["temporarily_unavailable"]), /any method may give/)
  assert.throws(() => change(["person_not_found"]), /not a code of GroupErrorCode/)
  assert.throws(() => change(["group_cycle", "group_cycle"]), /without doubles/)
  assert.throws(() => change("group_cycle"), /must be a list/)
  const joins = { ...table, "doc.join": { ...table["doc.join"], errors: ["too_large"] } }
  assert.deepEqual(methodFacts({ ...real, facts: joins })["doc.join"].errors, [
    "too_large",
  ])
  assert.throws(() => small({ changes: true, repeat: "once", errors: ["a"] }), /any enum/)
})

test("[CONTRACT-018|test|both-sides-have-the-codes] Rust and TypeScript name exactly the listed codes", () => {
  const rust = read(productOutputs.rustMethods)
  const map = read(productOutputs.methodMap)
  const codesIn = (text) => [...text.matchAll(/"([a-z0-9_]+)"/g)].map(([, code]) => code)
  const listed = Object.keys(facts).filter((method) => facts[method].errors)
  assert.ok(listed.length > 0)
  for (const method of listed) {
    const name = method.split(".").map((part) => part[0].toUpperCase() + part.slice(1))
    const type = `${name.join("")}Error`
    const code = rust.match(
      new RegExp(`impl ErrorCode for ${type} \\{([\\s\\S]*?)\\n\\}`),
    )[1]
    assert.deepEqual(codesIn(code), facts[method].errors, method)
    assert.match(
      rust,
      new RegExp(`NAME: &'static str = "${method}";[^}]*type Error = ${type};`),
    )
    const entry = map.match(new RegExp(`^  "${method}": \\{([^}]*)\\}`, "m"))[1]
    assert.deepEqual(codesIn(entry.split("errors:")[1]), facts[method].errors, method)
  }
  assert.doesNotMatch(map.match(/^ {2}"boat\.save": \{([^}]*)\}/m)[1], /errors/)
})

test("[CONTRACT-018|test|no-codes-of-its-own] an empty list is a type without values", () => {
  const rust = rustMethodTypes({
    methods: { "a.b": { params: null, result: null, lane: "requests", grant: null } },
    facts: { "a.b": { changes: false, errors: [] } },
    defs: real.defs,
    sharedEnums: new Set(),
    externalTypes: {},
    errorTable: {},
  })
  assert.match(rust, /pub enum ABError \{ {2}\}/)
  assert.match(rust, /type Error = ABError;/)
})

test("[CONTRACT-018|test|every-code-is-given] a listed enum has no code that none of its methods gives", () => {
  const { errorEnums } = real
  const never = (from) => neverGivenCodes(from, defs, errorEnums, sharedErrors)
  assert.deepEqual(never(facts), [])
  const errors = facts["group.move"].errors.filter((code) => code !== "group_cycle")
  assert.deepEqual(
    never({ ...facts, "group.move": { ...facts["group.move"], errors } }),
    ["group_cycle"],
  )
  const large = [{ name: "too_large", code: "response_too_large" }]
  assert.deepEqual(
    neverGivenCodes(
      { a: { errors: [] } },
      { E: { enum: ["too_large"] } },
      { a: "E" },
      large,
    ),
    ["too_large"],
  )
})

test("[CONTRACT-018|test|two-codes-one-name] codes that read the same in Rust are refused", () => {
  const types = (errors) =>
    rustMethodTypes({
      methods: { "a.b": { params: null, result: null, lane: "requests", grant: null } },
      facts: { "a.b": { changes: false, errors } },
      defs,
      sharedEnums: new Set(),
      externalTypes: {},
      errorTable: {},
    })
  assert.match(types(["a_1", "a_2"]), /pub enum ABError \{ A1,A2 \}/)
  assert.throws(() => types(["a_1", "a1"]), /same Rust name/)
})

test("[CONTRACT-017|test|a-code-brings-its-details] a listed code may bring a shape of the schema", () => {
  const change = (errors, errorDetails) =>
    methodFacts({
      ...real,
      methods: { "group.rename": methods["group.rename"] },
      facts: { "group.rename": { ...table["group.rename"], errors, errorDetails } },
    })["group.rename"].errorDetails
  const details = { group_cycle: "GroupRevisionConflictDetails" }
  assert.deepEqual(change(["group_cycle"], details), details)
  assert.throws(() => change(["group_too_deep"], details), /which it does not list/)
  assert.throws(() => change(undefined, details), /which it does not list/)
  assert.throws(() => change(["group_cycle"], { group_cycle: "Gone" }), /not an object/)
  assert.throws(
    () => change(["group_cycle"], { group_cycle: "GroupErrorCode" }),
    /not an object/,
  )
  const [plain, detailed] = [undefined, { a_b: "D" }].map((errorDetails) =>
    rustMethodTypes({
      methods: { "a.b": { params: null, result: null, lane: "requests", grant: null } },
      facts: { "a.b": { changes: false, errors: ["a_b", "c"], errorDetails } },
      defs,
      sharedEnums: new Set(),
      externalTypes: {},
      errorTable: {},
    }),
  )
  assert.doesNotMatch(plain, /fn details/)
  assert.match(detailed, /pub enum ABError \{ AB\(dto::D\),C \}/)
  assert.match(detailed, /Self::AB\(details\) => serde_json::to_value\(details\)\.ok\(\)/)
})

test("[CONTRACT-010|test|the-count-only-falls] a new method lists its errors", () => {
  const without = withoutListedErrors(facts).length
  assert.ok(
    without <= METHODS_WITHOUT_LISTED_ERRORS,
    `${without} methods do not list their errors; list those of the new one`,
  )
  assert.equal(
    without,
    METHODS_WITHOUT_LISTED_ERRORS,
    `only ${without} methods do not list their errors now; lower METHODS_WITHOUT_LISTED_ERRORS`,
  )
})

test("[CONTRACT-017|test|details-are-declared] details of a shared refusal are a shape of the schema", () => {
  const fieldsOf = (details, shapes = defs) =>
    sharedErrorFields(details, sharedErrors, shapes)
  assert.deepEqual(fieldsOf(json("method-facts.json").sharedErrorDetails), {
    revision_moved: ["revision"],
  })
  const same = Object.keys(defs).filter(
    (name) => /RevisionConflictDetails$/.test(name) && !name.startsWith("McpServers"),
  )
  assert.ok(same.length > 1)
  for (const name of same)
    assert.deepEqual(fieldsOf({ revision_moved: name }), { revision_moved: ["revision"] })
  assert.throws(() => fieldsOf({ gone: "X" }), /not a shared error/)
  assert.throws(() => fieldsOf({ busy: "X" }), /not a shape/)
  assert.throws(() => fieldsOf({ busy: "X" }, { X: {} }), /say nothing/)
  assert.throws(
    () => fieldsOf({ revision_moved: "McpServersRevisionConflictDetails" }),
    /a required count/,
  )
  const count = { type: "integer", minimum: 0 }
  const shape = (revision, required) =>
    fieldsOf({ busy: "X" }, { X: { properties: { revision }, required } })
  assert.deepEqual(shape(count, ["revision"]), { busy: ["revision"] })
  assert.throws(() => shape(count, []), /a required count/)
  assert.throws(() => shape({ type: "integer" }, ["revision"]), /a required count/)
  assert.throws(
    () => shape({ type: "number", minimum: 0 }, ["revision"]),
    /required count/,
  )
})

function parsed(source) {
  const rows = [
    ...source.matchAll(
      /^ {2}"([^"]+)": \{\s*changes: (\w+),\s*repeat: "(\w+)",\s*requestId: (\w+),?\s*(?:errors: \[([^\]]*)\],?\s*)?(?:errorDetails: (\{[^}]*\}),?\s*)?\}/gm,
    ),
  ]
  return {
    productMethodRules: Object.fromEntries(
      rows.map(([, method, changes, repeat, requestId, errors, details]) => [
        method,
        {
          changes: changes === "true",
          repeat,
          requestId: requestId === "true",
          ...(errors === undefined
            ? {}
            : { errors: [...errors.matchAll(/"([^"]+)"/g)].map(([, code]) => code) }),
          ...(details === undefined
            ? {}
            : {
                errorDetails: Object.fromEntries(
                  [...details.matchAll(/(\w+): "([^"]+)"/g)].map(([, ...pair]) => pair),
                ),
              }),
        },
      ]),
    ),
  }
}
