import assert from "node:assert/strict"
import { existsSync, readFileSync } from "node:fs"
import { test } from "node:test"
import { errorEnumsByMethod } from "./method-errors.mjs"
import {
  changesWithoutRequestId,
  methodFacts,
  neverGivenCodes,
  typescriptMethodRules,
  withoutListedErrors,
} from "./method-facts.mjs"
import {
  methodTypeName,
  ownErrorDetails,
  rustMethodTypes,
  sharedErrorEntries,
  sharedErrorFields,
} from "./method-types.mjs"
import { productOutputs } from "./outputs.mjs"
import { commonTimeLimits, ownedTimeLimits } from "./time-limits.mjs"

const at = (path) => new URL(`../../${path}`, import.meta.url)
const read = (path) => readFileSync(at(path), "utf8")
const json = (path) => JSON.parse(read(`protocol/product/${path}`))
const table = json("method-facts.json").methods
const sharedErrors = sharedErrorEntries(json("manifest.json").sharedErrors)
const methods = json("manifest.json").methods
const defs = json("v1.json").$defs
const product = await import(
  new URL("../../packages/nessa-client/src/generated/product.ts", import.meta.url)
)
const budgets = JSON.parse(read("protocol/defaults/agent-startup-budgets.json"))
const timeLimits = {
  common: commonTimeLimits(json("method-facts.json").timeLimits),
  owned: ownedTimeLimits(product, budgets),
}
const real = {
  timeLimits,
  facts: table,
  errorGroups: json("method-facts.json").errorGroups,
  methods,
  defs,
  errorEnums: errorEnumsByMethod(Object.keys(methods), defs),
  hints: json("surface-hints.json"),
  names: json("names.json"),
  sharedErrors,
}
const facts = methodFacts(real)

const METHODS_WITHOUT_LISTED_ERRORS = 351
const CHANGES_WITHOUT_REQUEST_ID = 169

const small = (fact, { hint, name = "things.rename", requestId = {} } = {}) =>
  methodFacts({
    timeLimits,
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

test("[CONTRACT-015|test|missing-means-careful] the client's table leaves out only the careful default", async () => {
  const { productMethodRules } = await import(at(productOutputs.methodRules))
  const careful = { changes: true, repeat: "once", requestId: false }
  for (const [method, rule] of Object.entries(facts))
    assert.deepEqual(productMethodRules[method] ?? careful, rule, method)
  assert.equal(Object.hasOwn(productMethodRules, "boat.disconnect"), false)
  assert.doesNotMatch(
    typescriptMethodRules({ "a.b": careful }, timeLimits.common),
    /"a\.b"/,
  )
  assert.match(
    typescriptMethodRules({ "a.b": { ...careful, requestId: true } }, timeLimits.common),
    /"a\.b": \{"changes":true,"repeat":"once","requestId":true\}/,
  )
  assert.match(
    typescriptMethodRules({ "a.b": { ...careful, errors: ["c"] } }, timeLimits.common),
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

test("[CONTRACT-018|test|codes-in-a-group] a method lists the codes of a group and its own beside them", () => {
  const errorGroups = { ...real.errorGroups, findingAGroup: ["group_not_found"] }
  const change = (errors, groups = errorGroups) =>
    methodFacts({
      ...real,
      errorGroups: groups,
      facts: { ...table, "group.rename": { ...table["group.rename"], errors } },
    })["group.rename"].errors
  const group = "findingAGroup"
  assert.deepEqual(change([{ group }, "group_cycle"]), ["group_not_found", "group_cycle"])
  assert.throws(() => change([{ group }, "group_not_found"]), /without doubles/)
  assert.throws(
    () => change([{ group: "reachingAChat" }]),
    /not a code of GroupErrorCode/,
  )
  for (const wrong of [{ group: "tea" }, { group: "toString" }, { group, plus: 1 }, null])
    assert.throws(() => change([wrong]), /one of the errorGroups/)
  assert.throws(() => change(["group_cycle"]), /No method lists the error group/)
})

test("[CONTRACT-025|test|beside-listed-errors-only] what goes beside any reason is a flat shape of a method with a list", () => {
  const change = (anyErrorDetails, errors) =>
    methodFacts({
      ...real,
      facts: {
        ...table,
        "group.rename": { ...table["group.rename"], errors, anyErrorDetails },
      },
    })["group.rename"].anyErrorDetails
  assert.equal(change("ConversationAgentExit", []), "ConversationAgentExit")
  assert.throws(() => change("ConversationAgentExit", undefined), /listed errors/)
  assert.throws(() => change("Tea", []), /not a shape of the schema/)
  assert.throws(() => change(["ConversationAgentExit"], []), /not a shape of the schema/)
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
      new RegExp(`impl ErrorCode for ${type} \\{([\\s\\S]*?)\\n    \\}`),
    )[1]
    assert.deepEqual(codesIn(code), facts[method].errors, method)
    const { anyErrorDetails } = facts[method]
    const held = anyErrorDetails
      ? `WithDetails<\\s*${type},\\s*dto::${anyErrorDetails},?\\s*>`
      : type
    assert.match(
      rust,
      new RegExp(`NAME: &'static str = "${method}";[^}]*type Error =\\s*${held};`),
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
    errorDetails: {},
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
      { a: ["E"] },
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
      errorDetails: {},
    })
  assert.match(types(["a_1", "a_2"]), /pub enum ABError \{ A1,A2 \}/)
  assert.throws(() => types(["a_1", "a1"]), /same Rust name/)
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

test("[CONTRACT-021|test|what-a-code-says-is-in-its-type] a method's own refusal says what the table names", () => {
  const rust = read(productOutputs.rustMethods)
  const { errorDetails } = json("method-facts.json")
  const variants = (method) => {
    const type = `${methodTypeName(method)}Error`
    return rust.match(new RegExp(`pub enum ${type} \\{([^}]*)\\}`))[1]
  }
  for (const [key, { shape, always }] of Object.entries(errorDetails)) {
    const [code, of] = key.split(".").reverse()
    const holds = always ? `(dto::${shape})` : `(Option<dto::${shape}>)`
    const giving = Object.keys(facts).filter(
      (method) =>
        facts[method].errors?.includes(code) &&
        (of === undefined
          ? !real.errorEnums[method].some((name) => errorDetails[`${name}.${code}`])
          : real.errorEnums[method].includes(of)),
    )
    assert.ok(giving.length > 0, key)
    for (const method of giving)
      assert.ok(
        variants(method).includes(
          `${methodTypeName(code.replaceAll("_", "."))}${holds},`,
        ),
        `${method} ${code}`,
      )
  }
})

const typesOf = (errorDetails, errorTable = { AErrorCode: ["a."], BErrorCode: ["b."] }) =>
  rustMethodTypes({
    methods: Object.fromEntries(
      ["a.x", "b.x"].map((name) => [
        name,
        { params: null, result: null, lane: "requests", grant: null },
      ]),
    ),
    facts: {
      "a.x": { changes: true, errors: ["held", "gone"] },
      "b.x": { changes: true, errors: ["held"] },
    },
    defs: { AErrorCode: { enum: ["held", "gone"] }, BErrorCode: { enum: ["held"] } },
    sharedEnums: new Set(),
    externalTypes: {},
    errorTable,
    errorDetails,
  })

test("[CONTRACT-021|test|details-may-be-missing] a refusal that cannot always say it holds an option", () => {
  const said = (always) => typesOf({ gone: { shape: "Why", always } })
  assert.match(said(true), /pub enum AXError \{ Held,Gone\(dto::Why\) \}/)
  assert.match(said(true), /Self::Gone\(details\) => Some\(json!\(details\)\),_ => None/)
  assert.match(said(false), /pub enum AXError \{ Held,Gone\(Option<dto::Why>\) \}/)
  assert.match(said(false), /Self::Gone\(details\) => details\.as_ref\(\)\.map/)
  assert.match(said(true), /Copy, PartialEq, Eq\)\]\npub enum BXError \{ Held \}/)
})

test("[CONTRACT-021|test|one-code-of-two-enums] an entry that names its enum is only for that enum", () => {
  const types = typesOf({
    "AErrorCode.held": { shape: "OfA", always: true },
    held: { shape: "OfAny", always: true },
  })
  assert.match(types, /pub enum AXError \{ Held\(dto::OfA\),Gone \}/)
  assert.match(types, /pub enum BXError \{ Held\(dto::OfAny\) \}/)
  assert.match(
    types,
    /impl ErrorCode for BXError [^\n]*\nfn details[^\n]*json!\(details\)\) \} \} \}/,
  )
  assert.match(
    typesOf({ "AErrorCode.held": { shape: "OfA", always: true } }),
    /pub enum BXError \{ Held \}/,
  )
  const said = { shape: "Of", always: true }
  assert.throws(
    () =>
      typesOf(
        { "AErrorCode.held": said, "BErrorCode.held": said },
        { AErrorCode: ["a.x"], BErrorCode: ["a.x"] },
      ),
    /are for one method/,
  )
})

test("[CONTRACT-021|test|details-are-flat] details hold no other shape and are generated", () => {
  const details = (extra) =>
    ownErrorDetails(
      { held: { shape: "Why", always: true } },
      {
        AErrorCode: { enum: ["held"] },
        Word: { type: "string" },
        Inner: { properties: {} },
        ...extra,
      },
      { "a.x": ["AErrorCode"] },
    )
  const holding = ($ref) => ({ Why: { properties: { of: { items: { $ref } } } } })
  assert.ok(details(holding("#/$defs/Word")))
  assert.throws(() => details(holding("#/$defs/Inner")), /holds Inner/)
  assert.throws(
    () => details({ Why: { properties: {}, "x-rust-type": "Why" } }),
    /written by hand/,
  )
})

test("[CONTRACT-021|test|details-of-a-code-nobody-gives-are-refused] details name a code and a shape", () => {
  const details = (table) => ownErrorDetails(table, defs, real.errorEnums)
  const said = { shape: "EnterpriseRefusedDetails", always: true }
  assert.throws(() => details({ gone: said }), /no method gives/)
  assert.throws(
    () => details({ "GroupErrorCode.enterprise_refused": said }),
    /no method gives/,
  )
  assert.throws(
    () => details({ enterprise_refused: { ...said, always: undefined } }),
    /must be \{ shape, always \}/,
  )
  assert.throws(
    () => details({ enterprise_refused: { ...said, more: 1 } }),
    /must be \{ shape, always \}/,
  )
  for (const shape of ["Gone", "GroupErrorCode"])
    assert.throws(
      () => details({ enterprise_refused: { ...said, shape } }),
      /not a shape of the schema/,
    )
})
