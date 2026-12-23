import assert from "node:assert/strict"
import { existsSync, readFileSync } from "node:fs"
import { test } from "node:test"
import {
  changesWithoutRequestId,
  methodFacts,
  typescriptMethodRules,
} from "./method-facts.mjs"
import { productOutputs } from "./outputs.mjs"

const at = (path) => new URL(`../../${path}`, import.meta.url)
const read = (path) => readFileSync(at(path), "utf8")
const json = (path) => JSON.parse(read(`protocol/product/${path}`))
const table = json("method-facts.json")
const real = {
  facts: table,
  methods: json("manifest.json").methods,
  defs: json("v1.json").$defs,
  hints: json("surface-hints.json"),
  names: json("names.json"),
}
const facts = methodFacts(real)

const CHANGES_WITHOUT_REQUEST_ID = 171

const small = (fact, { hint, name = "things.rename", requestId = {} } = {}) =>
  methodFacts({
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

function parsed(source) {
  const rows = [
    ...source.matchAll(
      /^ {2}"([^"]+)": \{\s*changes: (\w+),\s*repeat: "(\w+)",\s*requestId: (\w+),?\s*\}/gm,
    ),
  ]
  return {
    productMethodRules: Object.fromEntries(
      rows.map(([, method, changes, repeat, requestId]) => [
        method,
        { changes: changes === "true", repeat, requestId: requestId === "true" },
      ]),
    ),
  }
}
