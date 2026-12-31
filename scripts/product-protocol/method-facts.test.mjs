import assert from "node:assert/strict"
import { existsSync, readFileSync } from "node:fs"
import { test } from "node:test"
import { errorEnumsByMethod } from "./method-errors.mjs"
import {
  changesWithoutRequestId,
  methodFacts,
  neverGivenCodes,
  typescriptMethodRuleRows,
  withoutListedErrors,
} from "./method-facts.mjs"
import {
  methodTypeName,
  ownErrorDetails,
  rustMethodTypes,
  sharedErrorEntries,
  sharedErrorFields,
} from "./method-types.mjs"
import {
  publishedMethodTypes,
  publishedTsMethodMap,
  publishedTsMethodErrors,
  publishedTsMethodRules,
  publishedTsSharedTypes,
} from "./published-contract.mjs"
import { commonTimeLimits, ownedTimeLimits } from "./time-limits.mjs"
import { loadProductProtocol } from "./load-product.mjs"

const at = (path) => new URL(`../../${path}`, import.meta.url)
const read = (path) => readFileSync(at(path), "utf8")
const {
  factTable,
  manifest,
  schema: { $defs: defs },
  surfaceHints,
} = loadProductProtocol()
const table = factTable.methods
const sharedErrors = sharedErrorEntries(manifest.sharedErrors)
const methods = manifest.methods
const product = await publishedTsSharedTypes()
const budgets = JSON.parse(read("protocol/defaults/agent-startup-budgets.json"))
const timeLimits = {
  common: commonTimeLimits(factTable.timeLimits),
  owned: ownedTimeLimits(product, budgets),
}
const real = {
  timeLimits,
  facts: table,
  errorGroups: factTable.errorGroups,
  methods,
  defs,
  errorEnums: errorEnumsByMethod(Object.keys(methods), defs),
  hints: surfaceHints,
  sharedErrors,
}
const facts = methodFacts(real)

const METHODS_WITHOUT_LISTED_ERRORS = 24
const CHANGES_WITHOUT_REQUEST_ID = 168

const small = (
  fact,
  { hint, name = "things.rename", requestId = {}, revision = "integer" } = {},
) => ({
  "a.b": methodFacts({
    timeLimits,
    sharedErrors: [],
    errorEnums: {},
    facts: { [name]: fact },
    methods: { [name]: { params: "P" } },
    defs: {
      P: {
        properties: {
          ifRevision: { type: revision },
          digest: { type: "string" },
          thingId: {},
          requestId,
          note: {},
        },
        required: ["ifRevision", "digest", "thingId", "requestId"],
      },
    },
    hints: hint === undefined ? {} : { [name]: { readOnly: hint } },
  })[name],
})

test("[CONTRACT-011|test|every-method-has-a-row] a method without a row, or a row without a method, is refused", () => {
  assert.deepEqual(Object.keys(facts), Object.keys(real.methods))
  const { "groups.rename": gone, ...rest } = table
  assert.ok(gone)
  assert.throws(
    () => methodFacts({ ...real, facts: rest }),
    /groups\.rename has no row in protocol\/product\/method-facts\.json/,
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
    () => small({ changes: false, repeat: "safe", guard: "ifRevision" }),
    /for no other reason/,
  )
})

test("[CONTRACT-012|test|safe-for-a-reason] a change is safe only for a required guard or an ending", () => {
  const change = (fact, name, revision) =>
    small({ changes: true, repeat: "safe", ...fact }, { name, revision })
  assert.equal(change({ guard: "ifRevision" })["a.b"].repeat, "safe")
  assert.equal(change({ ends: "thingId" }, "things.delete")["a.b"].repeat, "safe")
  assert.equal(change({ ends: "thingId" }, "calls.endCall")["a.b"].repeat, "safe")
  assert.throws(() => change({}), /for its guard or for what it ends/)
  assert.throws(
    () => change({ guard: "ifRevision", ends: "thingId" }),
    /for its guard or/,
  )
  assert.throws(() => change({ proofs: ["crates/a.rs::b"] }), /for its guard or/)
  assert.throws(() => change({ guard: "note" }), /not a required param/)
  assert.throws(() => change({ guard: "thingId" }), /not a revision guard/)
  assert.throws(
    () => change({ guard: "ifRevision" }, undefined, "string"),
    /can come back/,
  )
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
          "groups.rename": {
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
  assert.throws(
    () => small({ changes: true, repeat: "once", guard: "ifRevision" }),
    /once/,
  )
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
  const { productMethodRules } = await publishedTsMethodRules()
  const careful = { changes: true, repeat: "once", requestId: false }
  const productMethodErrors = await publishedTsMethodErrors()
  for (const [method, { anyErrorDetails: _, errors, ...rule }] of Object.entries(facts)) {
    assert.deepEqual(productMethodRules[method] ?? careful, rule, method)
    assert.deepEqual(productMethodErrors[method], errors, method)
  }
  assert.equal(Object.hasOwn(productMethodRules, "window.openTab"), false)
  assert.doesNotMatch(typescriptMethodRuleRows({ "a.b": careful }).join("\n"), /"a\.b"/)
  assert.match(
    typescriptMethodRuleRows({ "a.b": { ...careful, requestId: true } }).join("\n"),
    /"a\.b": \{"changes":true,"repeat":"once","requestId":true\}/,
  )
  assert.equal(
    typescriptMethodRuleRows({ "a.b": { ...careful, errors: ["c"] } }).join("\n"),
    "",
  )
})

test("[CONTRACT-016|test|only-a-changes-own-id] only the id of the call itself leaves the client's params", () => {
  const map = publishedTsMethodMap()
  const params = (method) =>
    map.match(
      new RegExp(`"${method.replaceAll(".", "\\.")}": \\{\\s*params: ([^\\n;]+)`),
    )[1]
  assert.equal(params("sessions.send"), 'Omit<SessionSendParams, "requestId">')
  assert.equal(params("sessions.getReceipt"), "SessionsGetReceiptParams")
  assert.equal(params("groups.rename"), "GroupsRenameParams")
  assert.equal(
    params("sessions.resetWebhookCursor"),
    real.methods["sessions.resetWebhookCursor"].params,
  )
  const flagged = [...map.matchAll(/^ {2}"([^"]+)": \{([^}]*)\}/gm)]
    .filter(([, , body]) => /requestId: true/.test(body))
    .map(([, method]) => method)
  assert.deepEqual(
    flagged.sort(),
    Object.keys(facts)
      .filter((method) => facts[method].requestId)
      .sort(),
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
      facts: { ...table, "groups.rename": { ...table["groups.rename"], errors } },
    })
  assert.deepEqual(change(["group_not_found"])["groups.rename"].errors, [
    "group_not_found",
  ])
  assert.throws(() => change(["revision_moved"]), /any method may give/)
  assert.throws(() => change(["busy"]), /any method may give/)
  assert.throws(() => change(["person_not_found"]), /not a code of GroupErrorCode/)
  assert.throws(() => change(["group_cycle", "group_cycle"]), /without doubles/)
  assert.throws(() => change("group_cycle"), /must be a list/)
  const joins = {
    ...table,
    "docs.join": { ...table["docs.join"], errors: ["doc_too_large"] },
  }
  assert.deepEqual(methodFacts({ ...real, facts: joins })["docs.join"].errors, [
    "doc_too_large",
  ])
  assert.throws(() => small({ changes: true, repeat: "once", errors: ["a"] }), /any enum/)
})

test("[CONTRACT-018|test|codes-in-a-group] a method lists the codes of a group and its own beside them", () => {
  const errorGroups = { ...real.errorGroups, findingAGroup: ["group_not_found"] }
  const change = (errors, groups = errorGroups) =>
    methodFacts({
      ...real,
      errorGroups: groups,
      facts: { ...table, "groups.rename": { ...table["groups.rename"], errors } },
    })["groups.rename"].errors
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

test("[CONTRACT-026|test|beside-listed-errors-only] what goes beside any reason is a flat shape of a method with a list", () => {
  const change = (anyErrorDetails, errors) =>
    methodFacts({
      ...real,
      facts: {
        ...table,
        "groups.rename": { ...table["groups.rename"], errors, anyErrorDetails },
      },
    })["groups.rename"].anyErrorDetails
  assert.equal(change("SessionAgentExit", []), "SessionAgentExit")
  assert.throws(() => change("SessionAgentExit", undefined), /listed errors/)
  assert.throws(() => change("Tea", []), /not a shape of the schema/)
  assert.throws(() => change(["SessionAgentExit"], []), /not a shape of the schema/)
})

test("[CONTRACT-018|test|both-sides-have-the-codes] Rust and TypeScript name exactly the listed codes", () => {
  const rust = publishedMethodTypes()
  const map = publishedTsMethodMap()
  const codesIn = (text) =>
    [...text.matchAll(/"([A-Za-z0-9_]+)"/g)].map(([, code]) => code)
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
      ? `WithDetails<\\s*${type},\\s*(?:\\w+::)*${anyErrorDetails},?\\s*>`
      : type
    assert.match(
      rust,
      new RegExp(`NAME: &'static str = "${method}";[^}]*type Error =\\s*${held};`),
    )
    const entry = map.match(new RegExp(`^  "${method}": \\{([^}]*)\\}`, "m"))[1]
    assert.deepEqual(codesIn(entry.split("errors:")[1]), facts[method].errors, method)
  }
  assert.doesNotMatch(map.match(/^ {2}"replyStyles\.get": \{([^}]*)\}/m)[1], /errors/)
})

test("[CONTRACT-018|test|no-codes-of-its-own] an empty list is a type without values", () => {
  const rust = rustMethodTypes({
    methods: {
      "a.b": { params: null, result: "AResult", lane: "requests", grant: null },
    },
    facts: { "a.b": { changes: false, errors: [] } },
    enums: { "a.b": [] },
    errorDetails: {},
    path: (name) => `dto::${name}`,
  })
  assert.match(rust, /pub enum ABError \{ {2}\}/)
  assert.match(rust, /type Error = ABError;/)
})

test("[CONTRACT-018|test|every-code-is-given] a listed enum has no code that none of its methods gives", () => {
  const { errorEnums } = real
  const never = (from) => neverGivenCodes(from, defs, errorEnums, sharedErrors)
  assert.deepEqual(never(facts), [])
  const errors = facts["groups.move"].errors.filter((code) => code !== "group_cycle")
  assert.deepEqual(
    never({ ...facts, "groups.move": { ...facts["groups.move"], errors } }),
    ["group_cycle"],
  )
  const large = [{ name: "doc_too_large", code: "too_large" }]
  assert.deepEqual(
    neverGivenCodes(
      { a: { errors: [] } },
      { E: { enum: ["doc_too_large"] } },
      { a: ["E"] },
      large,
    ),
    ["doc_too_large"],
  )
})

test("[CONTRACT-018|test|two-codes-one-name] codes that read the same in Rust are refused", () => {
  const types = (errors) =>
    rustMethodTypes({
      methods: {
        "a.b": { params: null, result: "AResult", lane: "requests", grant: null },
      },
      facts: { "a.b": { changes: false, errors } },
      enums: { "a.b": [] },
      errorDetails: {},
      path: (name) => `dto::${name}`,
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
  assert.deepEqual(fieldsOf(factTable.sharedErrorDetails), {
    revision_moved: ["revision"],
  })
  const same = Object.keys(defs).filter(
    (name) => /RevisionConflictDetails$/.test(name) && !name.startsWith("McpServers"),
  )
  assert.deepEqual(same, ["RevisionConflictDetails"])
  assert.deepEqual(fieldsOf({ revision_moved: "RevisionConflictDetails" }), {
    revision_moved: ["revision"],
  })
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
  const rust = publishedMethodTypes()
  const { errorDetails } = factTable
  const variants = (method) => {
    const type = `${methodTypeName(method)}Error`
    return rust.match(new RegExp(`pub enum ${type} \\{([^}]*)\\}`))[1]
  }
  for (const [key, { shape, always }] of Object.entries(errorDetails)) {
    const [code, of] = key.split(".").reverse()
    const path = `(?:nessa_product_values::)?shapes::${shape}`
    const holds = always ? path : `Option<${path}>`
    const giving = Object.keys(facts).filter(
      (method) =>
        facts[method].errors?.includes(code) &&
        (of === undefined
          ? !real.errorEnums[method].some((name) => errorDetails[`${name}.${code}`])
          : real.errorEnums[method].includes(of)),
    )
    assert.ok(giving.length > 0, key)
    for (const method of giving)
      assert.match(
        variants(method),
        new RegExp(`${methodTypeName(code.replaceAll("_", "."))}\\(${holds}\\),`),
        `${method} ${code}`,
      )
  }
})

const typesOf = (
  errorDetails,
  enums = { "a.x": ["AErrorCode"], "b.x": ["BErrorCode"] },
) =>
  rustMethodTypes({
    methods: Object.fromEntries(
      ["a.x", "b.x"].map((name) => [
        name,
        { params: null, result: "AResult", lane: "requests", grant: null },
      ]),
    ),
    facts: {
      "a.x": { changes: true, errors: ["held", "gone"] },
      "b.x": { changes: true, errors: ["held"] },
    },
    enums,
    errorDetails,
    path: (name) => `dto::${name}`,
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
        { "a.x": ["AErrorCode", "BErrorCode"], "b.x": [] },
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
