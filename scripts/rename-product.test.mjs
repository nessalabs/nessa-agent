import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"
import { declaredRenames } from "./rename-product/align.mjs"
import { renameContract } from "./rename-product/contract.mjs"
import { applyEdits, joinEdits } from "./rename-product/edits.mjs"
import { changesIn, planRename } from "./rename-product/plan.mjs"
import { finish, renameProduct } from "./rename-product/rename.mjs"
import { rustEdits } from "./rename-product/rust.mjs"
import { schemaReadEdits } from "./rename-product/schema-reads.mjs"
import {
  decideText,
  textMatches,
  wordsOfPlan,
  wordsOfTable,
} from "./rename-product/text.mjs"
import {
  formatted,
  openTree,
  readContract,
  readTable,
  stateOf,
  writeResult,
} from "./rename-product/tree.mjs"
import { typescriptEdits } from "./rename-product/typescript.mjs"

const checkout = join(dirname(fileURLToPath(import.meta.url)), "..")

const contract = () => ({
  manifest: {
    path: "/session",
    handshakeMethod: "session.begin",
    methods: {
      "session.begin": { params: null, result: "Chat" },
      "chat.read": {
        params: "ChatReadParams",
        result: ["Chat", "Gone"],
        grant: "chat.read",
      },
      "chat.list": { params: null, result: "ChatList", grant: "chat.read" },
    },
    events: { "chat.changed": "Chat" },
  },
  schema: {
    $defs: {
      ChatReadParams: {
        type: "object",
        properties: { chatId: { type: "string" }, revision: { type: "integer" } },
        required: ["chatId", "revision"],
      },
      Chat: {
        type: "object",
        properties: {
          chatId: { type: "string" },
          revision: { type: "integer" },
          state: { type: "string", enum: ["chat_open", "gone"] },
          parts: {
            type: "array",
            items: { type: "object", properties: { chatId: { type: "string" } } },
          },
          parent: { oneOf: [{ $ref: "#/$defs/Gone" }, { type: "null" }] },
        },
        required: ["chatId"],
      },
      Gone: {
        type: "object",
        properties: { why: { $ref: "#/$defs/GoneCode" } },
        required: ["why"],
      },
      GoneCode: { type: "string", enum: ["chat_ended", "chat_deleted", "other"] },
      ChatList: {
        type: "object",
        "x-continues": "chats",
        properties: { chats: { type: "array", items: { $ref: "#/$defs/Chat" } } },
      },
    },
  },
  fixtures: { Chat: { chatId: "one", revision: 2, state: "chat_open", parent: null } },
  samples: {
    ChatList: {
      chats: [
        { chatId: "one", parts: [{ chatId: "two" }], parent: { why: "chat_ended" } },
      ],
    },
  },
  hints: { "chat.read": { readOnly: true } },
  exclusions: { "chat.list": "Not for the phone." },
})

const table = (session = "session") => {
  const upper = session[0].toUpperCase() + session.slice(1)
  return {
    methods: {
      "session.begin": { name: "connection.begin" },
      "chat.read": { name: `${session}s.get` },
      "chat.list": { name: `${session}s.list` },
    },
    events: { "chat.changed": { name: `${session}s.changed` } },
    types: {
      ChatReadParams: `${upper}sGetParams`,
      Chat: `${upper}View`,
      ChatList: `${upper}sListResult`,
    },
    fields: {
      ChatReadParams: { chatId: `${session}Id`, revision: "ifRevision" },
      Chat: { chatId: `${session}Id` },
      ChatList: { chats: "items" },
    },
    values: { "Chat.state": { chat_open: `${session}_open` } },
    errors: {
      GoneCode: { chat_ended: `${session}_gone`, chat_deleted: `${session}_gone` },
    },
    connection: { "/session": "/connection" },
  }
}

const renamed = (from = contract(), options = {}) =>
  renameContract(from, planRename({ table: table(), contract: from, ...options }))

function scratch(files, use) {
  const root = mkdtempSync(join(tmpdir(), "rename-product-test-"))
  const clean = () => rmSync(root, { recursive: true, force: true })
  try {
    for (const [file, text] of Object.entries(files)) {
      mkdirSync(dirname(join(root, file)), { recursive: true })
      writeFileSync(join(root, file), text)
    }
    const result = use(root)
    if (result instanceof Promise) return result.finally(clean)
    clean()
    return result
  } catch (error) {
    clean()
    throw error
  }
}

const applied = (edits, sources) =>
  Object.fromEntries(
    [...joinEdits(edits)].map(([file, list]) => [file, applyEdits(sources[file], list)]),
  )

test("[RENAME-001|test|todays-names] today's names become the new ones", () => {
  const plan = planRename({ table: table(), contract: contract() })
  assert.deepEqual(changesIn(plan), {
    methods: 3,
    events: 1,
    types: 3,
    fields: 4,
    values: 3,
  })
})

test("[RENAME-001|test|earlier-table] names of an earlier table become the new ones", () => {
  const before = renameContract(
    contract(),
    planRename({ table: table("talk"), contract: contract() }),
  )
  const plan = planRename({ table: table(), earlier: [table("talk")], contract: before })
  assert.equal(plan.methods.get("talks.get").target, "sessions.get")
  assert.equal(plan.fields.get("TalkView").get("talkId").target, "sessionId")
  assert.throws(
    () => planRename({ table: table(), contract: before }),
    /method talks\.get is not in the table/,
  )
})

test("[RENAME-001|test|both-at-once] old and new names can stand side by side", () => {
  const mixed = contract()
  mixed.manifest.methods["sessions.list"] = mixed.manifest.methods["chat.list"]
  delete mixed.manifest.methods["chat.list"]
  const plan = planRename({ table: table(), contract: mixed })
  assert.equal(plan.methods.get("chat.read").target, "sessions.get")
  assert.equal(plan.methods.get("sessions.list").target, "sessions.list")
})

test("[RENAME-001|test|unknown-thing] a method or event without a row stops it", () => {
  const more = contract()
  more.manifest.methods["chat.fork"] = { params: null }
  assert.throws(
    () => planRename({ table: table(), contract: more }),
    /method chat\.fork is not in the table/,
  )
  const coming = { ...table(), comingMethods: { "chat.fork": { name: "sessions.fork" } } }
  assert.equal(
    planRename({ table: coming, contract: more }).methods.get("chat.fork").target,
    "sessions.fork",
  )
  const told = contract()
  told.manifest.events["chat.ended"] = "Chat"
  assert.throws(
    () => planRename({ table: table(), contract: told }),
    /event chat\.ended is not in the table/,
  )
})

test("[RENAME-001|test|two-names] a thing under both its names stops it", () => {
  const both = contract()
  both.manifest.methods["sessions.get"] = both.manifest.methods["chat.read"]
  assert.throws(
    () => planRename({ table: table(), contract: both }),
    /method chat\.read has two names in the contract/,
  )
  const shared = table()
  shared.types.Gone = "GoneCode"
  shared.types.GoneCode = "GoneReason"
  assert.throws(
    () => planRename({ table: shared, contract: contract() }),
    /has two names|could be/,
  )
})

test("[RENAME-002|test|field-by-type] one word changes in one type and stays in another", () => {
  const { schema, manifest, hints, exclusions } = renamed()
  assert.deepEqual(Object.keys(schema.$defs.SessionsGetParams.properties), [
    "sessionId",
    "ifRevision",
  ])
  assert.deepEqual(schema.$defs.SessionsGetParams.required, ["sessionId", "ifRevision"])
  assert.ok(schema.$defs.SessionView.properties.revision)
  assert.equal(schema.$defs.SessionsListResult["x-continues"], "items")
  assert.deepEqual(manifest.methods["sessions.get"], {
    params: "SessionsGetParams",
    result: ["SessionView", "Gone"],
    grant: "chat.read",
  })
  assert.equal(manifest.path, "/connection")
  assert.equal(manifest.handshakeMethod, "connection.begin")
  assert.deepEqual(manifest.events, { "sessions.changed": "SessionView" })
  assert.deepEqual(hints, { "sessions.get": { readOnly: true } })
  assert.deepEqual(exclusions, { "sessions.list": "Not for the phone." })
  assert.deepEqual(Object.keys(manifest.methods), [
    "connection.begin",
    "sessions.get",
    "sessions.list",
  ])
})

test("[RENAME-002|test|nested-and-referenced] a field inside a field follows its type", () => {
  const { schema } = renamed()
  const view = schema.$defs.SessionView.properties
  assert.ok(view.parts.items.properties.sessionId)
  assert.equal(
    schema.$defs.SessionsListResult.properties.items.items.$ref,
    "#/$defs/SessionView",
  )
  assert.deepEqual(view.state.enum, ["session_open", "gone"])
})

test("[RENAME-002|test|samples] samples keep their values under the new names", () => {
  const { samples, fixtures } = renamed()
  assert.deepEqual(samples.ChatList, {
    items: [
      {
        sessionId: "one",
        parts: [{ sessionId: "two" }],
        parent: { why: "session_gone" },
      },
    ],
  })
  assert.deepEqual(fixtures.SessionView, {
    sessionId: "one",
    revision: 2,
    state: "session_open",
    parent: null,
  })
})

test("[RENAME-002|test|samples] a sample is read by the constant in it", () => {
  const from = contract()
  const variant = (kind, field) => ({
    type: "object",
    properties: { kind: { const: kind }, [field]: { type: "string" } },
  })
  from.schema.$defs.Either = {
    type: "object",
    properties: { one: { $ref: "#/$defs/One" } },
  }
  from.schema.$defs.One = {
    oneOf: [{ $ref: "#/$defs/First" }, { $ref: "#/$defs/Second" }],
  }
  from.schema.$defs.First = variant("first", "text")
  from.schema.$defs.Second = variant("second", "text")
  from.samples.Either = { one: { kind: "second", text: "a" } }
  const names = table()
  names.fields.First = { text: "wrong" }
  names.fields.Second = { text: "body" }
  const plan = planRename({ table: names, contract: from })
  assert.deepEqual(renameContract(from, plan).samples.Either, {
    one: { kind: "second", body: "a" },
  })
})

test("[RENAME-002|test|shared-errors] a shared error is sent under its own name", () => {
  const from = contract()
  from.manifest.sharedErrors = {
    busy: { wire: "later", meaning: "Later." },
    odd: { wire: "strange", meaning: "Odd." },
  }
  const plan = planRename({
    table: { ...table(), sharedErrors: { busy: "Later." } },
    contract: from,
  })
  assert.deepEqual(renameContract(from, plan).manifest.sharedErrors, {
    busy: { meaning: "Later." },
    odd: { wire: "strange", meaning: "Odd." },
  })
})

test("[RENAME-002|test|method-facts] what is known of a method moves with it", () => {
  const from = contract()
  from.facts = {
    sharedErrorDetails: { busy: "Gone" },
    methods: {
      "chat.read": {
        changes: true,
        guard: "revision",
        errors: ["chat_ended", "chat_deleted", "other"],
      },
      "chat.list": { changes: false },
    },
  }
  const names = { ...table(), sharedErrors: { other: "Any method." } }
  names.types.Gone = "Missing"
  from.errorEnums = { "chat.read": ["GoneCode"], "chat.list": [] }
  const run = () =>
    renameContract(from, planRename({ table: names, contract: from })).facts
  assert.deepEqual(run(), {
    sharedErrorDetails: { busy: "Missing" },
    methods: {
      "sessions.get": { changes: true, guard: "ifRevision", errors: ["session_gone"] },
      "sessions.list": { changes: false },
    },
  })
  from.schema.$defs.OtherCode = { type: "string", enum: ["other"] }
  names.errors.OtherCode = { other: "a" }
  names.types.OtherCode = "OtherCode"
  names.errors.GoneCode.other = "b"
  from.facts.methods["chat.read"].errors = ["other"]
  assert.deepEqual(run().methods["sessions.get"].errors, ["b"])
  from.errorEnums["chat.read"] = ["GoneCode", "OtherCode"]
  assert.throws(run, /other could be b or a/)
  from.facts.methods["chat.read"].errors = ["gone"]
  assert.throws(run, /gone could be nothing/)
})

test("[RENAME-002|test|time-limit-params] the params a time limit reads get their new names", () => {
  const from = contract()
  const limited = (answeredWithin) => {
    from.facts = { methods: { "chat.read": { answeredWithin } } }
    return renamed(from).facts.methods["sessions.get"].answeredWithin
  }
  assert.deepEqual(limited({ limit: "start", with: ["chatId", "why"] }), {
    limit: "start",
    with: ["sessionId", "why"],
  })
  assert.deepEqual(limited({ limit: 60, plus: "revision" }), {
    limit: 60,
    plus: "ifRevision",
  })
  assert.equal(limited(60), 60)
})

test("[RENAME-002|test|refusal-details] what a refusal says beside its code moves with it", () => {
  const from = contract()
  const count = (description) => ({
    type: "object",
    description,
    properties: { revision: { type: "integer", minimum: 0, description } },
    required: ["revision"],
  })
  Object.assign(from.schema.$defs, {
    Moved: count("Any."),
    ChatMoved: count("A chat."),
    Why: { type: "object", properties: { why: { type: "string" } } },
  })
  const details = { shape: "ChatMoved", always: true }
  from.errorEnums = { "chat.read": ["GoneCode"], "chat.list": ["GoneCode"] }
  from.facts = {
    sharedErrorDetails: { moved: "Moved" },
    errorDetails: {
      chat_deleted: details,
      "GoneCode.other": { shape: "Why", always: false },
    },
    errorGroups: { reading: ["chat_deleted", "other"] },
    methods: {
      "chat.read": { errors: [{ group: "reading" }, "chat_ended"] },
      "chat.list": { errors: [{ group: "reading" }], anyErrorDetails: "Chat" },
    },
  }
  const names = { ...table(), sharedErrors: { moved: "Read it again." } }
  names.types.Why = "Reason"
  names.types.GoneCode = "MissingCode"
  names.errors.GoneCode = { chat_deleted: "moved", other: "unknown" }
  const run = (options) =>
    renameContract(from, planRename({ table: names, contract: from }), options)
  const merged = run()
  assert.deepEqual(merged.facts, {
    sharedErrorDetails: { moved: "Moved" },
    errorDetails: { "MissingCode.unknown": { shape: "Reason", always: false } },
    errorGroups: { reading: ["unknown"] },
    methods: {
      "sessions.get": { errors: [{ group: "reading" }, "chat_ended"] },
      "sessions.list": { errors: [{ group: "reading" }], anyErrorDetails: "SessionView" },
    },
  })
  assert.ok(!Object.hasOwn(merged.schema.$defs, "ChatMoved"))
  from.areas = { shapes: { shared: ["ChatMoved", "Moved"] }, events: {} }
  from.fixtures.ChatMoved = { revision: 1 }
  assert.deepEqual(run().areas.shapes.shared, ["Moved"])
  assert.ok(!Object.hasOwn(run().fixtures, "ChatMoved"))
  from.schema.$defs.Gone.properties.moved = { $ref: "#/$defs/ChatMoved" }
  assert.ok(Object.hasOwn(run().schema.$defs, "ChatMoved"))
  delete from.schema.$defs.Gone.properties.moved
  const apart = run({ apart: true })
  assert.deepEqual(apart.facts.errorDetails.moved_merged1, details)
  assert.deepEqual(apart.facts.errorGroups.reading, ["moved_merged1", "unknown"])
  assert.ok(Object.hasOwn(apart.schema.$defs, "ChatMoved"))
  names.fields.ChatMoved = { revision: "version" }
  assert.throws(run, /chat_deleted cannot become moved/)
  delete names.fields.ChatMoved
  details.always = false
  assert.throws(run, /chat_deleted cannot become moved/)
  details.always = true
  from.facts.errorDetails.chat_deleted.shape = "Why"
  assert.throws(run, /chat_deleted cannot become moved: every method shares moved/)
})

test("[RENAME-002|test|areas] shapes and events that a hand placed keep their place", () => {
  const from = contract()
  from.areas = {
    shapes: { shared: ["Chat", "Gone"] },
    events: { work: ["chat.changed"] },
  }
  assert.deepEqual(renamed(from).areas, {
    shapes: { shared: ["SessionView", "Gone"] },
    events: { work: ["sessions.changed"] },
  })
})

test("[RENAME-002|test|follow-changes] the shape a follow sends gets its new name", () => {
  const from = contract()
  from.manifest.methods["chat.list"].change = "Chat"
  assert.equal(renamed(from).manifest.methods["sessions.list"].change, "SessionView")
})

test("[RENAME-002|test|one-name-twice] two fields can't get one name", () => {
  const names = table()
  names.fields.Chat.state = "sessionId"
  const from = contract()
  assert.throws(
    () => renameContract(from, planRename({ table: names, contract: from })),
    /sessionId would be the name of two things/,
  )
})

test("[RENAME-001|test|unknown-thing] a value that the contract lacks stops it", () => {
  const names = table()
  names.values["Chat.state"].chat_shut = "session_shut"
  assert.throws(
    () => planRename({ table: names, contract: contract() }),
    /value Chat\.state: chat_shut is not in the contract/,
  )
})

test("[RENAME-002|test|merged-codes] two codes that become one are listed once", () => {
  const from = contract()
  const plan = planRename({ table: table(), contract: from })
  assert.deepEqual(renameContract(from, plan).schema.$defs.GoneCode.enum, [
    "session_gone",
    "other",
  ])
  assert.deepEqual(
    renameContract(from, plan, { apart: true }).schema.$defs.GoneCode.enum,
    ["session_gone_merged1", "session_gone_merged2", "other"],
  )
})

test("[RENAME-002|test|merged-codes] a code that becomes a shared one is kept apart to compare", () => {
  const from = contract()
  from.facts = { methods: { "chat.read": { errors: ["other"] } } }
  from.errorEnums = { "chat.read": ["GoneCode"] }
  const names = { ...table(), sharedErrors: { busy: "Later." } }
  names.errors.GoneCode = { other: "busy" }
  const errorsOf = (options) =>
    renameContract(from, planRename({ table: names, contract: from }), options).facts
      .methods["sessions.get"].errors
  assert.deepEqual(errorsOf({ apart: true }), ["busy_merged1"])
  assert.deepEqual(errorsOf(), [])
})

test("[RENAME-003|test|declarations] codes that become one are compared one by one", async () => {
  const from = contract()
  const code = ({ schema }) => {
    const type = schema.$defs.GoneCode ?? schema.$defs.Missing
    return `enum GoneCode { ${type.enum.join(", ")} }\n`
  }
  const { tree, tools, asked } = world(from, {})
  tree.generated = () => new Map([["a.rs", code(from)]])
  tools.generate = (next) => {
    asked.push(next)
    return new Map([["a.rs", code(next)]])
  }
  let declared
  tools.rust = (given) => {
    declared = given
    return { edits: [], missed: [] }
  }
  await renameProduct({ tree, tools, table: table(), decisions: [] })
  assert.deepEqual(
    declared[0].names.map(({ from: old, to }) => [old, to]),
    [
      ["chat_ended", "session_gone"],
      ["chat_deleted", "session_gone"],
    ],
  )
})

test("[RENAME-003|test|declarations] names that differ are renames", () => {
  const { names, texts } = declaredRenames(
    'enum Code { ChatEnded, ChatDeleted }\nfn f() { match x { Self::ChatEnded => { "chat_ended" } } }',
    'enum Code {\n  SessionGone,\n  SessionGoneMerged2,\n}\nfn f() { match x { Self::SessionGone => "session_gone", } }',
    "rust",
  )
  assert.deepEqual(
    names.map(({ from, to }) => [from, to]),
    [
      ["ChatEnded", "SessionGone"],
      ["ChatDeleted", "SessionGone"],
      ["ChatEnded", "SessionGone"],
    ],
  )
  assert.deepEqual(
    texts.map(({ from, to }) => [from, to]),
    [['"chat_ended"', '"session_gone"']],
  )
})

test("[RENAME-003|test|comments-left] a comment that differs is no rename", () => {
  const { names } = declaredRenames(
    "/** A chat. */\ntype A =\n  | 'x'\n  | 'y' // chat",
    "/** A session, longer. */\ntype A = 'x' | 'y'",
    "typescript",
  )
  assert.deepEqual(names, [])
})

test("[RENAME-003|test|declarations] a list of imports may change its order", () => {
  const rust = (list, name) => `#![x]\nuse a::{${list}};\nuse b::C;\nstruct ${name};`
  const { names } = declaredRenames(
    rust("Chat, Gone", "A"),
    rust("Gone, View", "B"),
    "rust",
  )
  assert.deepEqual(
    names.map(({ from, to }) => [from, to]),
    [["A", "B"]],
  )
  const script = (list, name) =>
    `import type { ${list} } from "./a"\nimport b from "b"\ntype ${name} = 1`
  assert.deepEqual(
    declaredRenames(
      script("Chat, Gone", "A"),
      script("Gone, View", "B"),
      "typescript",
    ).names.map(({ from, to }) => [from, to]),
    [["A", "B"]],
  )
})

test("[RENAME-003|test|other-difference] a type that changed its place stops it", async () => {
  const { tree, tools, asked } = world(contract(), {})
  const names = table()
  names.fields = {}
  const flat = ({ schema }) =>
    Object.keys(schema.$defs)
      .map((type) => `export interface ${type} {}\n`)
      .join("")
  tree.generated = () => new Map([["generated.ts", flat(contract())]])
  tools.generate = (next) => {
    asked.push(next)
    return new Map([
      [
        "generated.ts",
        flat(next)
          .split(/(?<=\n)/)
          .reverse()
          .join(""),
      ],
    ])
  }
  await assert.rejects(
    renameProduct({ tree, tools, table: names, decisions: [] }),
    /stands where/,
  )
})

test("[RENAME-003|test|declarations] a list of codes may get longer", () => {
  const { names } = declaredRenames(
    'const all = ["one", "same"]\ntype A = 1',
    'const all = ["one", "two", "three"]\ntype B = 1',
    "typescript",
  )
  assert.deepEqual(
    names.map(({ from, to }) => [from, to]),
    [["A", "B"]],
  )
})

test("[RENAME-003|test|other-difference] code that differs otherwise stops it", () => {
  assert.throws(
    () => declaredRenames("type A = B", "type A = B[]", "typescript"),
    /differs in more than names/,
  )
  assert.throws(
    () => declaredRenames("type A = B; type C = D", "type A = B", "typescript"),
    /differs in more than names/,
  )
})

test("[RENAME-003|test|declarations] the generator's own reads follow the plan", () => {
  const plan = planRename({ table: table(), contract: contract() })
  const source = [
    "const chat = schema.$defs.Chat.properties",
    "const { chatId } = chat",
    "use(chat.parts, schema.$defs.ChatReadParams.properties.revision)",
    'const named = ["Chat", "other"]',
    "const any = definition.properties?.chatId",
  ].join("\n")
  const edits = schemaReadEdits("generate.mjs", source, plan)
  assert.equal(
    applied(edits, { "generate.mjs": source })["generate.mjs"],
    [
      "const chat = schema.$defs.SessionView.properties",
      "const { sessionId: chatId } = chat",
      "use(chat.parts, schema.$defs.SessionsGetParams.properties.ifRevision)",
      'const named = ["SessionView", "other"]',
      "const any = definition.properties?.sessionId",
    ].join("\n"),
  )
})

test("[RENAME-003|test|declarations] a start of method names becomes what it covered", () => {
  const plan = planRename({ table: table(), contract: contract() })
  const run = (source) =>
    applied(schemaReadEdits("errors.mjs", source, plan), { "errors.mjs": source })[
      "errors.mjs"
    ]
  assert.equal(run('of({ Chat: ["a"] })'), 'of({ SessionView: ["a"] })')
  assert.equal(run('of(["chat."], "Gone.")'), 'of(["sessions."], "Gone.")')
  assert.equal(
    run('of(["chat."], ["chat.read"])'),
    'of(["sessions.list"], ["chat.read"])',
  )
})

const wire = "export interface Chat {\n  chatId: string\n}\n"
const screen = [
  'import type { Chat } from "./wire"',
  "interface Row {",
  "  chatId: string",
  "}",
  "export const rowOf = (chat: Chat): Row => ({ chatId: chat.chatId })",
  "export const chatOf = ({ chatId }: Row): Chat => ({ chatId })",
  "export const idOf = ({ chatId }: Chat) => chatId",
  "",
].join("\n")
const project = {
  "tsconfig.json":
    '{ "compilerOptions": { "strict": true, "types": [] }, "include": ["."] }',
  "wire.ts": wire,
  "screen.ts": screen,
}
const newWire = "export interface SessionView {\n  sessionId: string\n}\n"

const typescriptResult = () =>
  scratch(project, (root) =>
    typescriptEdits({
      root,
      projects: ["tsconfig.json"],
      declared: [{ file: "wire.ts", ...declaredRenames(wire, newWire, "typescript") }],
    }),
  )

test("[RENAME-004|test|typescript-uses] every use of a type and its field is renamed", () => {
  const { edits, missed } = typescriptResult()
  assert.deepEqual(missed, [])
  const result = applied(edits, project)
  assert.equal(result["wire.ts"], newWire)
  assert.match(result["screen.ts"], /import type \{ SessionView \} from/)
  assert.match(result["screen.ts"], /=> \(\{ chatId: chat\.sessionId \}\)/)
})

test("[RENAME-004|test|same-word-elsewhere] another type's field of that name stays", () => {
  const { edits } = typescriptResult()
  assert.match(
    applied(edits, project)["screen.ts"],
    /interface Row \{\n {2}chatId: string/,
  )
})

test("[RENAME-004|test|shorthand] a local variable keeps its name", () => {
  const { edits } = typescriptResult()
  const result = applied(edits, project)["screen.ts"]
  assert.match(
    result,
    /\(\{ chatId \}: Row\): SessionView => \(\{ sessionId: chatId \}\)/,
  )
  assert.match(result, /\(\{ sessionId: chatId \}: SessionView\) => chatId/)
})

const languageServer = `
import { readFileSync } from "node:fs"
let buffer = Buffer.alloc(0)
const send = (message) => {
  const text = JSON.stringify({ jsonrpc: "2.0", ...message })
  process.stdout.write("Content-Length: " + Buffer.byteLength(text) + "\\r\\n\\r\\n" + text)
}
const texts = new Map()
const answer = ({ id, method, params }) => {
  if (method === "initialize") send({ id, result: {} })
  if (method === "initialized") {
    send({ id: 900, method: "workspace/configuration", params: { items: [{}] } })
    send({ method: "experimental/serverStatus", params: { quiescent: false } })
    send({ method: "experimental/serverStatus", params: { quiescent: true } })
  }
  if (method === "textDocument/didOpen")
    texts.set(params.textDocument.uri, params.textDocument.text)
  if (method === "textDocument/rename") {
    const uri = params.textDocument.uri
    const line = texts.get(uri).split("\\n")[params.position.line]
    const word = /^\\w+/.exec(line.slice(params.position.character))[0]
    if (word === "moved") return send({ id, result: { documentChanges: [{ kind: "rename" }] } })
    if (word === "refused") return send({ id, error: { code: 1, message: "cannot rename" } })
    const other = new URL("use.rs", uri).href
    send({ id, result: { documentChanges: [uri, other].map((each) => ({
      textDocument: { uri: each },
      edits: (texts.get(each) ?? readFileSync(new URL(each), "utf8")).split("\\n").flatMap((text, line) =>
        [...text.matchAll(new RegExp("\\\\b" + word + "\\\\b", "g"))].map(({ index }) => ({
          range: { start: { line, character: index }, end: { line, character: index + word.length } },
          newText: params.newName,
        }))),
    })) } })
  }
}
process.stdin.on("data", (part) => {
  buffer = Buffer.concat([buffer, part])
  for (;;) {
    const head = buffer.indexOf("\\r\\n\\r\\n")
    if (head < 0) return
    const size = Number(/\\d+/.exec(buffer.toString("ascii", 0, head))[0])
    if (buffer.length < head + 4 + size) return
    answer(JSON.parse(buffer.toString("utf8", head + 4, head + 4 + size)))
    buffer = buffer.subarray(head + 4 + size)
  }
})
`

test("[RENAME-004|test|re-exports] a type's new name is the exported one", () => {
  const files = {
    ...project,
    "wire.ts": `${wire}export const chatParts = 1\n`,
    "index.ts":
      'export type { Chat } from "./wire"\nexport { chatParts } from "./wire"\n',
    "use.ts":
      'import { type Chat, chatParts } from "./index"\nexport const all = (c: Chat) => ({ c, chatParts })\n',
  }
  const { edits, missed } = scratch(files, (root) =>
    typescriptEdits({
      root,
      projects: ["tsconfig.json"],
      declared: [
        {
          file: "wire.ts",
          ...declaredRenames(
            files["wire.ts"],
            `${newWire}export const sessionParts = 1\n`,
            "typescript",
          ),
        },
      ],
    }),
  )
  assert.deepEqual(missed, [])
  const result = applied(edits, files)
  assert.equal(
    result["index.ts"],
    'export type { SessionView } from "./wire"\nexport { sessionParts } from "./wire"\n',
  )
  assert.equal(
    result["use.ts"],
    'import { type SessionView, sessionParts } from "./index"\nexport const all = (c: SessionView) => ({ c, chatParts: sessionParts })\n',
  )
})

test("[RENAME-004|test|disagreement] what TypeScript refuses or answers twice is told", () => {
  const declared = (names) => [{ file: "wire.ts", names }]
  const run = (names) =>
    scratch(project, (root) =>
      typescriptEdits({ root, projects: ["tsconfig.json"], declared: declared(names) }),
    )
  const keyword = run([{ start: wire.indexOf("string"), from: "string", to: "b" }])
  assert.equal(keyword.missed.length, 1)
  const start = wire.indexOf("Chat")
  const twice = run([
    { start, from: "Chat", to: "SessionView" },
    { start, from: "Chat", to: "Talk" },
  ])
  assert.throws(() => joinEdits(twice.edits), /would be SessionView and Talk/)
})

test("[RENAME-004|test|unread-file] a file that no project reads is told", () => {
  const { missed } = scratch({ ...project, "wire.ts": wire }, (root) =>
    typescriptEdits({
      root,
      projects: ["tsconfig.json"],
      declared: [{ file: "other/gone.ts", names: [{ start: 0, from: "a", to: "b" }] }],
    }),
  )
  assert.match(missed[0].why, /no project reads/)
})

test("[RENAME-004|test|rust-uses] a language server that can't read the code stops it", async () => {
  const sick = languageServer.replace(
    "params: { quiescent: true }",
    'params: { quiescent: true, health: "error", message: "no workspace" }',
  )
  await scratch({ "server.mjs": sick }, (root) =>
    assert.rejects(
      rustEdits({ root, command: [process.execPath, "server.mjs"], declared: [] }),
      /can't read the code: no workspace/,
    ),
  )
})

test("[RENAME-004|test|rust-uses] the language server's edits land where it said", async () => {
  const files = {
    "wire.rs":
      "pub struct Chat {\n    pub chat_id: String,\n    pub refused: u8,\n    pub moved: u8,\n}\n",
    "use.rs": 'fn id(chat: Chat) { let _ = ("é😀", chat.chat_id); }\n',
    "server.mjs": languageServer,
  }
  const next =
    "pub struct SessionView {\n    pub session_id: String,\n    pub allowed: u8,\n    pub gone: u8,\n}\n"
  await scratch(files, async (root) => {
    const { edits, missed } = await rustEdits({
      root,
      command: [process.execPath, "server.mjs"],
      declared: [{ file: "wire.rs", ...declaredRenames(files["wire.rs"], next, "rust") }],
    })
    assert.equal(
      applied(edits, files)["use.rs"],
      'fn id(chat: SessionView) { let _ = ("é😀", chat.session_id); }\n',
    )
    assert.deepEqual(
      missed.map(({ from, why }) => [from, why]),
      [
        ["refused", "cannot rename"],
        ["moved", "asks to rename a file"],
      ],
    )
  })
})

test("[RENAME-004|test|rust-uses] a language server that ends stops it", async () => {
  await scratch({ "server.mjs": "process.exit(3)" }, (root) =>
    assert.rejects(
      rustEdits({ root, command: [process.execPath, "server.mjs"], declared: [] }),
      /ended with 3/,
    ),
  )
})

test("[RENAME-004|test|rust-uses] one that ends halfway stops it too", async () => {
  const dying = languageServer.replace(
    'if (word === "refused") return',
    'if (word === "Chat") process.exit(9)\n    if (word === "refused") return',
  )
  const text = "pub struct Chat {\n    pub chat_id: String,\n}\n"
  const next = "pub struct SessionView {\n    pub session_id: String,\n}\n"
  await scratch({ "wire.rs": text, "use.rs": "", "server.mjs": dying }, (root) =>
    assert.rejects(
      rustEdits({
        root,
        command: [process.execPath, "server.mjs"],
        declared: [{ file: "wire.rs", ...declaredRenames(text, next, "rust") }],
      }),
      /ended with 9/,
    ),
  )
})

test("[RENAME-004|test|disagreement] two new names for one place stop it", () => {
  const edit = { file: "a.ts", start: 0, end: 4, from: "chat", to: "session" }
  assert.equal(joinEdits([edit, { ...edit }]).get("a.ts").length, 1)
  assert.throws(
    () => joinEdits([edit, { ...edit, to: "talk" }]),
    /would be session and talk/,
  )
  assert.throws(() => joinEdits([edit, { ...edit, start: 2, end: 6 }]), /overlap/)
  assert.throws(() => applyEdits("else", [edit]), /expected chat/)
})

const inText = (
  text,
  decisions = [],
  { elsewhere = new Set(), file = "a/b.rs", compiled } = {},
) => {
  const plan = planRename({ table: table(), contract: contract() })
  const words = wordsOfPlan(plan, elsewhere)
  const matches = textMatches({ files: [[file, text]], words, compiled })
  const result = decideText({ matches, decisions, taken: new Set() })
  return { ...result, text: applied(result.edits, { [file]: text })[file] ?? text }
}

test("[RENAME-005|test|method-in-string] a method's name in a string is ours", () => {
  const { text, undecided } = inText(
    'call("chat.read"); // `chat.list`, chat.list. x.chat.list my.chat',
  )
  assert.equal(
    text,
    'call("sessions.get"); // `sessions.list`, chat.list. x.chat.list my.chat',
  )
  assert.deepEqual(
    undecided.map(({ from }) => from),
    ["chat.list", "chat.list"],
  )
})

test("[RENAME-005|test|method-in-string] code that reads like a method stays", () => {
  const source = "let x = chat.read; chat.list.first(); // `chat.list`"
  const { text, undecided } = inText(source)
  assert.equal(text, "let x = chat.read; chat.list.first(); // `sessions.list`")
  assert.deepEqual(undecided, [])
})

test("[RENAME-005|test|permission-of-the-same-name] a permission's name is asked about", () => {
  const { text, undecided } = inText('allow("chat.read")', [], {
    elsewhere: new Set(["chat.read"]),
  })
  assert.equal(text, 'allow("chat.read")')
  assert.deepEqual(
    undecided.map(({ from }) => from),
    ["chat.read"],
  )
})

test("[RENAME-005|test|undecided] a field in untyped text needs a decision", () => {
  const source = 'json!({ "chatId": 1, "revision": 2 }) // ChatReadParams'
  assert.deepEqual(
    inText(source).undecided.map(({ from }) => from),
    ["chatId", "revision", "ChatReadParams"],
  )
  const decided = inText(source, [
    { paths: "a/**", words: ["revision"], do: "keep" },
    { paths: "a/*.rs", kinds: ["field"], do: "rename", to: "sessionId" },
    { paths: "a/*.rs", do: "rename" },
  ])
  assert.deepEqual(decided.undecided, [])
  assert.equal(
    decided.text,
    'json!({ "sessionId": 1, "revision": 2 }) // SessionsGetParams',
  )
  const other = inText(source, [{ paths: "c/**", do: "rename" }])
  assert.equal(other.undecided.length, 3)
})

test("[RENAME-005|test|undecided] a field that stays in some type needs a named target", () => {
  const { undecided } = inText('"revision"', [{ paths: "a/**", do: "rename" }])
  assert.deepEqual(undecided[0].targets, ["ifRevision", "revision"])
})

test("[RENAME-005|test|every-kind-of-text] text is found wherever it is written", () => {
  const words = (text, options) =>
    inText(text, [], options).undecided.map(({ from }) => from)
  assert.deepEqual(words(String.raw`let x = "{\"chatId\":1}"; "Chat"`), [
    "chatId",
    "Chat",
  ])
  const inside = { file: "a/b.ts" }
  assert.equal(
    inText(
      'const a = /["`]/; const b = `x ${call("chat.read")} \"chat.list\"`',
      [],
      inside,
    ).text,
    'const a = /["`]/; const b = `x ${call("sessions.get")} \"sessions.list\"`',
  )
  assert.deepEqual(words("read(chat.chatId) // it's", inside), [])
  assert.deepEqual(words('"/result/chatId" + "target.chatId"'), ["chatId", "chatId"])
  assert.deepEqual(
    words("const { chatId } = Chat", { file: "a/b.html", compiled: () => false }),
    ["chatId", "Chat"],
  )
  assert.deepEqual(words("`chat.read()`", { file: "a.md" }), ["chat.read"])
  assert.deepEqual(words("{ chatId: id }", { file: "a.md" }), ["chatId"])
})

test("[RENAME-005|test|code-no-compiler-reads] names in such code are asked about", () => {
  const options = { file: "a/b.mjs", compiled: () => false }
  const { undecided } = inText("read(it.chatId, Chat)", [], options)
  assert.deepEqual(
    undecided.map(({ kind, from }) => [kind, from]),
    [
      ["code", "chatId"],
      ["code", "Chat"],
    ],
  )
})

test("[RENAME-005|test|untyped-in-typescript] a key that no type covers is asked about", () => {
  const files = {
    ...project,
    "send.ts": [
      'import type { Chat } from "./wire"',
      "declare function request(method: string, params: unknown): any",
      'request("chat.read", { chatId: "one" })',
      "export const typed: Chat = { chatId: request('a', {}).chatId }",
      "export const { chatId } = request('b', 1)",
      "export const local = ({ chatId: 'x' } as Record<string, string>).chatId",
      "export const part = ({ chatId, ...rest }: Record<string, unknown>) => [chatId, rest]",
      "export const cast = (it: unknown) => (it as { chatId?: string }).chatId",
      "declare function any<T>(it: T): void; any({ chatId: 'x' })",
    ].join("\n"),
  }
  const { properties, edits } = scratch(files, (root) =>
    typescriptEdits({
      root,
      projects: ["tsconfig.json"],
      declared: [{ file: "wire.ts", ...declaredRenames(wire, newWire, "typescript") }],
      words: new Map([["chatId", {}]]),
    }),
  )
  const lines = properties
    .filter(({ file }) => file === "send.ts")
    .map(({ start }) => files["send.ts"].slice(0, start).split("\n").length)
  assert.deepEqual(lines, [3, 4, 5, 6, 6, 7, 8, 8, 9])
  assert.deepEqual(
    properties.filter(({ file }) => file === "screen.ts").map(({ kind }) => kind),
    ["copy", "copy", "copy"],
  )
  assert.ok(edits.some(({ file, from }) => file === "send.ts" && from === "chatId"))
})

test("[RENAME-005|test|prefix] a start of method names is asked about", () => {
  const { undecided } = inText('m.starts_with("chat.") // chat.* and session.', [])
  assert.deepEqual(
    undecided.map(({ kind, from, targets }) => [kind, from, targets]),
    [
      ["prefix", "chat.", ["sessions."]],
      ["prefix", "chat.", ["sessions."]],
    ],
  )
  assert.equal(
    inText("`chat.${name}`", [{ paths: "**", do: "rename" }], { file: "a/b.ts" }).text,
    "`sessions.${name}`",
  )
})

test("[RENAME-005|test|wrong-decision] a line that isn't a decision stops it", async () => {
  const { tree, tools } = world(contract(), {})
  for (const wrong of [
    { paths: "*", do: "renme" },
    { paths: "*", do: "keep", word: ["a"] },
    { paths: "*", do: "keep", kinds: ["fields"] },
    { do: "keep" },
  ])
    await assert.rejects(
      renameProduct({ tree, tools, table: table(), decisions: [wrong] }),
      /not a decision/,
    )
  const typo = inText('"chatId"', [{ paths: "**", do: "rename", to: "sesionId" }])
  assert.equal(typo.undecided.length, 1)
})

test("[RENAME-005|test|every-row] every name the table changes is looked for", () => {
  const from = readContract(checkout)
  const real = readTable(checkout)
  const plan = planRename({ table: real, contract: from })
  const now = wordsOfPlan(plan, new Set())
  const next = renameContract(from, plan)
  const later = wordsOfTable(real, [], next)
  const rows = [
    ...["methods", "events", "undeclaredEvents", "types", "connection"].flatMap(
      (section) =>
        Object.entries(real[section]).map(([old, row]) => [old, row.name ?? row]),
    ),
    ...["fields", "values", "errors"].flatMap((section) =>
      Object.values(real[section]).flatMap(Object.entries),
    ),
  ].filter(([old, to]) => old !== to)
  assert.ok(rows.length > 1500)
  const text = `${JSON.stringify(next.schema)}${JSON.stringify(next.manifest)}`
  for (const [old, to] of rows) {
    assert.ok(now.get(old)?.targets.has(to), old)
    assert.ok(later.has(old) || text.includes(`"${old}"`), old)
  }
})

test("[RENAME-005|test|every-kind-of-text] a plain word between escaped quotes is read", () => {
  const { undecided } = inText(String.raw`let x = "{\"revision\":1} revision";`)
  assert.equal(undecided.length, 1)
})

test("[RENAME-005|test|every-kind-of-text] a path, a code and a raw string are read", () => {
  const { undecided } = inText(
    'route("/session", x) + br#"{"chatId":1}"# + "is chat_ended here" + "/sessions /a/session"',
  )
  assert.deepEqual(
    undecided.map(({ from, targets }) => [from, targets]),
    [
      ["chatId", ["sessionId"]],
      ["chat_ended", ["session_gone"]],
      ["/session", ["/connection"]],
    ],
  )
})

test("[RENAME-005|test|every-kind-of-text] comments and the text of a page are read", () => {
  const words = (text, file) =>
    inText(text, [], { file }).undecided.map(({ from }) => from)
  assert.deepEqual(words("/* chatId */ fn a() {} // ChatList", "a.rs"), [
    "chatId",
    "ChatList",
  ])
  assert.deepEqual(words("const a = <p>The chatId is</p>", "a.tsx"), ["chatId"])
})

test("[RENAME-005|test|untyped-in-typescript] a type that knows the name isn't listed as untyped", () => {
  const generated = `${wire}export const sample: unknown = { chatId: 1 }\n`
  const files = {
    ...project,
    "wire.ts": generated,
    "screen.ts": [
      'import type { Chat } from "./wire"',
      "type Own = { chatId: string } | { hooks: string }",
      "export const own: Own = { chatId: 'x' }",
      "export const other: Own = { hooks: 'x' }",
      "export const id = (it: Chat | null) => it?.chatId",
      "export const deep = ({ a: { chatId } }: { a: Record<string, unknown> }) => chatId",
    ].join("\n"),
  }
  const { properties } = scratch(files, (root) =>
    typescriptEdits({
      root,
      projects: ["tsconfig.json"],
      declared: [{ file: "wire.ts", names: [] }],
      words: new Map([
        ["chatId", {}],
        ["hooks", {}],
      ]),
    }),
  )
  assert.deepEqual(
    properties.map(({ file, from, kind }) => [file, from, kind]),
    [
      ["screen.ts", "chatId", "copy"],
      ["screen.ts", "hooks", "copy"],
      ["screen.ts", "chatId", "copy"],
      ["screen.ts", "hooks", "copy"],
      ["screen.ts", "chatId", "untyped"],
    ],
  )
})

test("[RENAME-006|test|old-names-left] a method that has yet to come is looked for", () => {
  const coming = { ...table(), comingMethods: { "chat.fork": { name: "sessions.fork" } } }
  assert.ok(wordsOfTable(coming, [], renamed()).has("chat.fork"))
})

test("[RENAME-005|test|records] what a review or a record said stays", () => {
  const decisions = JSON.parse(
    readFileSync(join(checkout, "scripts/rename-product/decisions.json"), "utf8"),
  )
  for (const file of [
    "docs/reviews/one/two.md",
    "docs/adr/1.md",
    "verification/eval/desktop/evidence/a/b.json",
  ])
    assert.equal(inText("chat.read", decisions, { file }).text, "chat.read")
})

test("[RENAME-005|test|the-other-protocol] its files and names are not ours", () => {
  const tree = openTree(checkout)
  for (const name of ["conversation.read", "credential.issue", "rule.change"])
    assert.ok(tree.elsewhere().has(name), name)
  const files = tree.sources().map(([file]) => file)
  assert.ok(!files.includes("packages/nessa-client/src/generated/protocol.ts"))
  assert.ok(!files.includes("protocol/manifest.json"))
  assert.ok(files.includes("packages/nessa-client/src/index.ts"))
  for (const file of ["README.md", "packages/nessa-client/examples/side-chat/index.html"])
    assert.ok(files.includes(file), file)
  assert.ok(files.some((file) => file.endsWith(".swift")))
  assert.ok(!files.includes("packages/nessa-client/src/generated/product.ts"))
})

test("[RENAME-005|test|stale-decision] a decision that matches nothing is told", () => {
  const { stale } = inText("nothing", [{ paths: "a/**", do: "rename" }])
  assert.equal(stale.length, 1)
})

const generatedOf = ({ schema }) =>
  Object.entries(schema.$defs)
    .filter(([, { properties }]) => properties)
    .map(
      ([type, { properties }]) =>
        `export interface ${type} {\n${Object.keys(properties)
          .map((name) => `  ${name}: string\n`)
          .join("")}}\n`,
    )
    .join("")

function world(from, sources) {
  const files = { "generated.ts": generatedOf(from), "generate.mjs": "", ...sources }
  const asked = []
  return {
    asked,
    files,
    tree: {
      read: (file) => files[file],
      contract: () => from,
      generated: () => new Map([["generated.ts", files["generated.ts"]]]),
      generatorSources: () => [["generate.mjs", files["generate.mjs"]]],
      sources: () => Object.entries(files).filter(([file]) => !/^generate/.test(file)),
      elsewhere: () => new Set(),
      contractIn: () => asked.at(-1),
    },
    tools: {
      generate: (next) => {
        asked.push(next)
        return new Map([["generated.ts", generatedOf(next)]])
      },
      typescript: () => ({ edits: [], missed: [] }),
      rust: () => ({ edits: [], missed: [] }),
    },
  }
}

test("[RENAME-006|test|twice] a second run changes nothing", async () => {
  const { tree, tools, asked } = world(renamed(), { "a.ts": 'call("sessions.get")' })
  const result = await renameProduct({ tree, tools, table: table(), decisions: [] })
  assert.equal(result.files.size, 0)
  assert.equal(asked.length, 0)
})

test("[RENAME-006|test|old-names-left] a second run tells which old names are left", async () => {
  const { tree, tools } = world(renamed(), { "a.ts": 'call("chat.read") // "talks.get"' })
  const run = (decisions) =>
    renameProduct({ tree, tools, table: table(), earlier: [table("talk")], decisions })
  const result = await run([])
  assert.deepEqual(
    result.undecided.map(({ from, targets }) => [from, targets]),
    [
      ["chat.read", ["sessions.get"]],
      ["talks.get", ["sessions.get"]],
    ],
  )
  assert.equal(finish(result, { dryRun: false }).failed, true)
  assert.deepEqual((await run([{ paths: "*.ts", do: "keep" }])).undecided, [])
  assert.equal((await run([{ paths: "*.ts", do: "rename" }])).undecided.length, 2)
  tools.typescript = () => ({
    read: new Set(["a.ts"]),
    properties: [{ file: "a.ts", start: 0, from: "chatId", kind: "untyped" }],
  })
  assert.equal((await run([])).undecided[0].kind, "untyped")
})

test("[RENAME-006|test|old-names-left] it looks at code, fields and starts of names too", async () => {
  const { tree, tools } = world(renamed(), {
    "a.mjs": "read(x.chatId, ChatList)",
    "b.rs": 'x.starts_with("chat.")',
  })
  const result = await renameProduct({ tree, tools, table: table(), decisions: [] })
  assert.deepEqual(
    result.undecided.map(({ kind, from }) => [kind, from]),
    [
      ["code", "chatId"],
      ["code", "ChatList"],
      ["prefix", "chat."],
    ],
  )
})

test("[RENAME-006|test|old-names-left] an old word that is also a new one is no leftover", () => {
  const names = { methods: { "a.one": { name: "a.two" }, "a.two": { name: "a.three" } } }
  const words = wordsOfTable({ ...names, types: {}, fields: {}, events: {} }, [], {
    schema: { $defs: {} },
    manifest: { methods: { "a.two": {}, "a.three": {} }, events: {} },
  })
  assert.deepEqual([...words.keys()], ["a.one"])
})

test("[RENAME-006|test|by-way-of-an-earlier-table] both ways end with one contract", () => {
  const talk = table("talk")
  const before = renameContract(
    contract(),
    planRename({ table: talk, contract: contract() }),
  )
  assert.deepEqual(renamed(before, { earlier: [talk] }), renamed())
})

test("[RENAME-006|test|twice] the real table renames the real contract once", () => {
  const from = readContract(checkout)
  const real = readTable(checkout)
  const next = renameContract(from, planRename({ table: real, contract: from }))
  const again = planRename({ table: real, contract: next })
  assert.deepEqual(Object.values(changesIn(again)), [0, 0, 0, 0, 0])
  const names = new Set(Object.keys(next.schema.$defs))
  for (const [, type] of JSON.stringify(next.schema).matchAll(/#\/\$defs\/(\w+)/g))
    assert.ok(names.has(type), type)
  for (const { params, result } of Object.values(next.manifest.methods))
    for (const type of [params, result].flat()) if (type) assert.ok(names.has(type), type)
})

test("[RENAME-007|test|dry-run] the edits are told and the files untouched", async () => {
  const { tree, tools, files } = world(contract(), { "a.ts": 'call("chat.read")' })
  const before = structuredClone(files)
  const result = await renameProduct({ tree, tools, table: table(), decisions: [] })
  assert.equal(result.files.get("a.ts"), 'call("sessions.get")')
  assert.match(result.files.get("generated.ts"), /interface SessionView/)
  assert.deepEqual(files, before)
})

test("[RENAME-007|test|dry-run] edits, text and what is open come together", async () => {
  const from = contract()
  const generatedText = generatedOf(from)
  const { tree, tools } = world(from, {
    "generate.mjs":
      'const a = schema.$defs.Chat; say("chatId", "revision", it.Gone, it.ChatList)',
    "a.ts": 'use(Chat, "chat.read", "chatId", revision)',
    "b.mjs": "x.chatId",
    "c.rs": "x.chat_id",
  })
  tree.elsewhere = () => new Set(["chat.list"])
  tools.typescript = (declared, words) => {
    assert.ok(words.has("chatId"))
    const start = generatedText.indexOf("Chat {")
    return {
      edits: [
        { file: "a.ts", start: 4, end: 8, from: "Chat", to: "SessionView" },
        { file: "a.ts", start: 24, end: 30, from: "chatId", to: "typed" },
        { file: "generated.ts", start, end: start + 4, from: "Chat", to: "SessionView" },
      ],
      missed: [],
      read: new Set(["a.ts"]),
      properties: [
        { file: "a.ts", start: 33, from: "revision", kind: "untyped" },
        { file: "names.json", start: 1, from: "revision", kind: "untyped" },
      ],
    }
  }
  tools.rust = () => ({
    edits: [],
    missed: [{ file: "c.rs", start: 1, from: "a", why: "no" }],
  })
  const result = await renameProduct({ tree, tools, table: table(), decisions: [] })
  assert.equal(
    result.files.get("a.ts"),
    'use(SessionView, "sessions.get", "typed", revision)',
  )
  assert.match(result.files.get("generate.mjs"), /\$defs\.SessionView; say\("sessionId"/)
  assert.match(result.files.get("generated.ts"), /interface SessionView/)
  assert.deepEqual(result.problems, ["c.rs at 1: a: no"])
  assert.deepEqual(
    result.undecided.map(({ file, kind, from: word }) => [file, kind, word]),
    [
      ["generate.mjs", "field", "revision"],
      ["generate.mjs", "code", "ChatList"],
      ["a.ts", "untyped", "revision"],
      ["b.mjs", "code", "chatId"],
    ],
  )
})

test("[RENAME-007|test|stopped-run] what a compiler refused is a problem", async () => {
  const { tree, tools } = world(contract(), {})
  tools.typescript = (declared) => ({
    edits: [],
    missed: declared.flatMap(({ file, names }) =>
      names.slice(0, 1).map((name) => ({ file, ...name, why: "refused" })),
    ),
  })
  const result = await renameProduct({
    tree,
    tools,
    table: table(),
    decisions: [{ paths: "gone/**", do: "keep" }],
  })
  assert.equal(result.problems.length, 2)
  assert.match(result.problems[0], /refused/)
  assert.match(result.problems[1], /matches nothing/)
})

test("[RENAME-007|test|stopped-run] a generator that ignores the new names stops it", async () => {
  const { tree, tools } = world(contract(), {})
  tree.contractIn = () => contract()
  await assert.rejects(
    renameProduct({ tree, tools, table: table(), decisions: [] }),
    /did not work from the renamed contract/,
  )
})

test("[RENAME-007|test|stopped-run] what can't be formatted is never written", () => {
  const files = new Map([
    ["a/one.ts", "const  a = 1;"],
    ["a/two.rs", "mod gone;\nfn  a() {}"],
  ])
  const result = formatted(checkout, files)
  assert.equal(result.get("a/one.ts"), "const a = 1\n")
  assert.equal(result.get("a/two.rs"), "mod gone;\nfn a() {}\n")
  assert.throws(() => formatted(checkout, new Map([["a.ts", "const ="]])))
  assert.throws(() => formatted(checkout, new Map([["a.rs", "fn ("]])))
})

test("[RENAME-007|test|stopped-run] work done while it ran is not overwritten", () => {
  scratch({ "a.ts": "const a = 1\n", "b.ts": "one\n" }, (root) => {
    symlinkSync(join(checkout, "node_modules"), join(root, "node_modules"))
    const git = (...args) =>
      execFileSync("git", ["-c", "user.name=a", "-c", "user.email=a@b", ...args], {
        cwd: root,
      })
    git("init", "-q")
    git("add", "a.ts", "b.ts")
    git("commit", "-qm", "one", "--no-verify")
    const state = stateOf(root)
    const files = new Map([["a.ts", "const b = 1\n"]])
    writeFileSync(join(root, "b.ts"), "two\n")
    assert.throws(() => writeResult(root, state, files), /changed while the script ran/)
    assert.equal(readFileSync(join(root, "a.ts"), "utf8"), "const a = 1\n")
    writeFileSync(join(root, "b.ts"), "one\n")
    writeResult(root, state, files)
    assert.match(readFileSync(join(root, "a.ts"), "utf8"), /^const b = 1/)
  })
})

test("[RENAME-007|test|stopped-run] nothing is written while anything is open", () => {
  const files = new Map([["a.ts", "new"]])
  const run = (result, dryRun = false) => {
    const written = []
    const end = finish(
      { files, problems: [], undecided: [], ...result },
      { dryRun, write: (each) => written.push(each) },
    )
    return { ...end, written: written.length }
  }
  assert.deepEqual(run({}), { open: 0, wrote: true, failed: false, written: 1 })
  assert.deepEqual(run({ problems: ["one"] }), {
    open: 1,
    wrote: false,
    failed: true,
    written: 0,
  })
  assert.equal(run({ undecided: [{}] }).written, 0)
  assert.equal(run({}, true).written, 0)
  assert.equal(run({ files: new Map() }).written, 0)
})
