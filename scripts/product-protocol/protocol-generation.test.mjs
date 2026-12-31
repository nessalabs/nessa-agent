import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import {
  cpSync,
  mkdtempSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"
import test from "node:test"
import { coreWireContract } from "./core-contract.mjs"
import {
  clientAreaOutputs,
  productSchemaOutputs,
  protocolOutputs,
  productOutputs as productArtifacts,
  surfaceCatalogOutputs,
} from "./outputs.mjs"
import { areaFilePath, loadProductProtocol, PRODUCT_META_PATH } from "./load-product.mjs"

const root = fileURLToPath(new URL("../../", import.meta.url))
const contract = coreWireContract(root)
const genericOutputs = Object.values(protocolOutputs).map(({ path }) => path)
const productOutputs = [
  ...Object.values(productArtifacts),
  ...surfaceCatalogOutputs,
  ...clientAreaOutputs,
]
const productOutputsWithSchemas = [...productSchemaOutputs, ...productOutputs]

test("event filter bounds and conditional metadata publish from their schema owner", () =>
  fixture((path) => {
    edit(path, "protocol/product/v1.json", (schema) => {
      const kinds = schema.$defs.SessionsFollowParams.properties.kinds
      kinds.minItems = 2
      kinds.maxItems = 3
      schema.$defs.SessionEvent.allOf[0].then.required.push("name")
    })
    const result = generate(path, "generate-product-protocol")
    assert.equal(result.status, 0, result.stderr)
    const ts = readFileSync(
      join(path, "packages/nessa-client/src/generated/areas/sessions/types.ts"),
      "utf8",
    )
    const rust = readFileSync(
      join(path, "crates/nessa-contract-sessions/src/limits.rs"),
      "utf8",
    )
    assert.match(ts, /required: \["turnId", "status", "name"\]/)
    assert.match(rust, /MIN_FOLLOWED_EVENT_KINDS: usize = 2;/)
    assert.match(rust, /MAX_FOLLOWED_EVENT_KINDS: usize = 3;/)
  }))

test("[ONSCREEN-025|unit|limits-of-one-owner] the limits of what a card shows come from the schema", () =>
  fixture((path) => {
    const inTrips = (change) => (schema) => change(schema.$defs.TripRow.properties)
    edit(
      path,
      "protocol/product/v1.json",
      inTrips(({ text }) => (text.maxLength = 33)),
    )
    const result = generate(path, "generate-product-protocol")
    assert.equal(result.status, 0, result.stderr)
    const rust = readFileSync(
      join(path, "crates/nessa-workspace-windows/src/limits.rs"),
      "utf8",
    )
    assert.match(rust, /MAX_ROW_CHARS: usize = 33;/)
    edit(path, "protocol/product/v1.json", ({ $defs }) => {
      $defs.ScreenAction.properties.name.maxLength = 81
      $defs.ScreenClicked.properties.name.maxLength = 81
    })
    assert.equal(generate(path, "generate-product-protocol").status, 0)
    const host = readFileSync(join(path, "src-tauri/src/screen_limits.rs"), "utf8")
    assert.match(host, /MAX_CLICK_NAME_CHARS: usize = 81;/)
    edit(
      path,
      "protocol/product/v1.json",
      inTrips(({ note }) => (note.maxLength = 9)),
    )
    const refused = generate(path, "generate-product-protocol")
    assert.match(refused.stderr, /limits for MAX_TIME_CHARS disagree/)
  }))

test("[APPRIGHT-001|unit|right-declared-once] a right published for one method reaches both languages", () =>
  fixture((path) => {
    edit(path, "protocol/product/manifest.json", (manifest) => {
      manifest.rightGroups.issues = { read: ["own"], change: ["own"] }
      manifest.methods["issues.update"].right = "issues.change"
    })
    const result = generate(path, "generate-product-protocol")
    assert.equal(result.status, 0, result.stderr)
    const read = (name) => readFileSync(join(path, name), "utf8")
    const ts = read("packages/nessa-client/src/generated/areas/work/types.ts")
    const rust = read("crates/nessa-types/src/app_rights.rs")
    for (const text of [ts, rust]) {
      assert.match(text, /"issues\.change"/)
      assert.doesNotMatch(text, /"issues\.change\.everywhere"/)
      assert.match(text, /"sessions\.change\.everywhere"/)
    }
    assert.match(ts, /"issues\.change": \["issues\.read", "issues\.change"\]/)
    assert.match(rust, /Self::IssuesChange => &\[Self::IssuesRead, Self::IssuesChange\]/)
    assert.match(
      read("crates/nessa-gateway/src/product/method_list.rs"),
      /meta::<nessa_contract_work::methods::IssuesUpdate>\(\s*Some\(/,
    )
  }))

test("[APPRIGHT-007|unit|no-own-part] changing may reach everywhere only while reading is the app's own", () =>
  fixture((path) => {
    edit(path, "protocol/product/manifest.json", (manifest) => {
      manifest.rightGroups.issues = { read: ["own"], change: ["everywhere"] }
      for (const method of Object.values(manifest.methods))
        if (method.right === "issues.change") method.right = "issues.change.everywhere"
    })
    const result = generate(path, "generate-product-protocol")
    assert.equal(result.status, 0, result.stderr)
    const ts = readFileSync(
      join(path, "packages/nessa-client/src/generated/areas/work/types.ts"),
      "utf8",
    )
    const included = /export const appRightsIncluded[^]*?\n\}/.exec(ts)[0]
    assert.doesNotMatch(included, /"issues\.change"|"issues\.read\.everywhere"/)
    assert.match(
      ts,
      /"issues\.change\.everywhere": \["issues\.read", "issues\.change\.everywhere"\]/,
    )
    const rust = readFileSync(join(path, "crates/nessa-types/src/app_rights.rs"), "utf8")
    assert.match(
      rust,
      /Self::IssuesChangeEverywhere => Some\(AppMethodRight \{\s*group: AppRightGroup::Issues,\s*access: AppRightAccess::Change,\s*reach: AppRightReach::Everywhere,/,
    )
    const methods = readFileSync(
      join(path, "crates/nessa-gateway/src/product/method_list.rs"),
      "utf8",
    ).replace(/\s+/g, " ")
    const reach = (name) =>
      methods.match(
        new RegExp(
          `meta::<[^:>]+::methods::${name}>\\( Some\\([^)]*AppRightReach::(\\w+)`,
        ),
      )?.[1]
    assert.equal(reach("IssuesCreate"), "Everywhere")
    assert.equal(reach("IssuesList"), "Own")
  }))

test("[APPRIGHT-001|unit|unknown-right-refused] an undeclared group, access or reach publishes nothing", () => {
  const change = (right) => (manifest) =>
    (manifest.methods["issues.update"].right = right)
  for (const [spoil, told] of [
    [change("vault.read"), /declared group/],
    [change("issues.write"), /declared group/],
    [change("issues.change.everywhere.all"), /declared group/],
    [change("issues.change.own"), /not a declared right/],
    [change("records.change.everywhere"), /not a declared right/],
    [change("usage.change"), /not a declared right/],
    [change("everything"), /declared group/],
    [
      (manifest) => (manifest.rightGroups.everything = { read: ["own"] }),
      /the right to all of them/,
    ],
    [change(null), /declared group/],
    [
      (manifest) => (manifest.rightGroups.vault = { read: ["own"] }),
      /no method asks for/,
    ],
    [(manifest) => delete manifest.rightGroups.issues.read, /not a declared right/],
    [
      (manifest) => (manifest.rightGroups.usage.read = ["own", "everywhere"]),
      /usage lists read own, which no method asks for/,
    ],
    [(manifest) => (manifest.rightGroups.issues = {}), /reaches of each access/],
    [(manifest) => (manifest.rightGroups.issues.read = ["all"]), /reaches of each/],
    [(manifest) => (manifest.rightGroups.issues.write = ["own"]), /reaches of each/],
  ])
    fixture((path) => {
      edit(path, "protocol/product/manifest.json", spoil)
      const result = unchanged(path, productOutputs, () =>
        generate(path, "generate-product-protocol"),
      )
      assert.match(result.stderr, told)
    })
})

function fixture(run) {
  const path = mkdtempSync(join(tmpdir(), "nessa-generation-"))
  try {
    for (const name of [
      "protocol",
      "scripts/product-protocol",
      "scripts/generate-protocol-types.mjs",
      "scripts/generate-product-protocol.mjs",
      "prettier.config.js",
      "package.json",
      "crates/nessa-session-records/src/stream_fact.rs",
      "crates/nessa-session-records/src/physical_record.rs",
      "crates/nessa-agent-ports/src/agent_execution/mcp_servers/server.rs",
      "crates/nessa-gateway/src/product/app_tabs.rs",
      "crates/nessa-agent-ports/src/agent_execution/mcp_servers/launch.rs",
      "crates/nessa-conversation/src/domain/value_objects/channel.rs",
      "crates/nessa-conversation/src/domain/value_objects/vm_lifetime.rs",
      "crates/nessa-agent-domain/src/agent_execution/permissions/value_objects/review_limits.rs",
      "crates/nessa-agent-ports/src/agent_execution/executions/events.rs",
      "crates/nessa-agent-domain/src/agent_execution/prompts/value_objects/artifact_ask.rs",
      "crates/nessa-artifacts/src/domain/comments.rs",
      "crates/nessa-agent-domain/src/agent_execution/questions/value_objects/question.rs",
      "crates/nessa-protocol/src/protocol/encode.rs",
      "crates/nessa-protocol/src/relay.rs",
      "crates/nessa-auth-pairing/src/domain/pairing/value_objects/wire-values.json",
    ]) {
      mkdirSync(dirname(join(path, name)), { recursive: true })
      cpSync(join(root, name), join(path, name), { recursive: true })
    }
    symlinkSync(join(root, "node_modules"), join(path, "node_modules"))
    writeFileSync(
      join(path, "scripts/product-protocol/core-contract.mjs"),
      `export {applyCoreWireBounds} from ${JSON.stringify(join(root, "scripts/product-protocol/core-contract.mjs"))}; export function coreWireContract(){return ${JSON.stringify(contract)}}`,
    )
    for (const name of [...genericOutputs, ...productOutputs]) {
      mkdirSync(dirname(join(path, name)), { recursive: true })
      writeFileSync(join(path, name), "unpublished sentinel\n")
    }
    run(path)
  } finally {
    rmSync(path, { recursive: true, force: true })
  }
}
function writeJson(target, value) {
  writeFileSync(target, JSON.stringify(value))
}
function edit(path, name, change) {
  if (name === "protocol/product/v1.json") {
    const loaded = loadProductProtocol(path)
    const { schema, meta, allAreas, shapeOwners } = loaded
    change(schema)
    const { $defs, ...schemaMeta } = schema
    writeJson(join(path, PRODUCT_META_PATH), { ...meta, schema: schemaMeta })
    const byArea = Object.fromEntries(allAreas.map((area) => [area, {}]))
    for (const [key, value] of Object.entries($defs)) {
      const owner = Object.hasOwn(shapeOwners, key) ? shapeOwners[key] : "shared"
      byArea[owner][key] = value
    }
    for (const area of allAreas)
      writeJson(join(path, areaFilePath(area, "schema.json")), { $defs: byArea[area] })
    return
  }
  if (name === "protocol/product/manifest.json") {
    const loaded = loadProductProtocol(path)
    const { manifest, meta, names, allAreas } = loaded
    change(manifest)
    const { methods, events, ...manifestMeta } = manifest
    writeJson(join(path, PRODUCT_META_PATH), { ...meta, manifest: manifestMeta })
    const methodsByArea = Object.fromEntries(allAreas.map((area) => [area, {}]))
    const eventsByArea = Object.fromEntries(allAreas.map((area) => [area, {}]))
    const existingEventOwner = {}
    for (const area of allAreas) {
      const existing = JSON.parse(
        readFileSync(join(path, areaFilePath(area, "manifest.json")), "utf8"),
      )
      for (const ev of Object.keys(existing.events ?? {})) existingEventOwner[ev] = area
    }
    for (const [key, value] of Object.entries(methods ?? {})) {
      const owner = names.methods[key]?.area ?? "desk"
      methodsByArea[owner][key] = value
    }
    for (const [key, value] of Object.entries(events ?? {})) {
      const owner = existingEventOwner[key] ?? names.events[key]?.area ?? "shared"
      eventsByArea[owner][key] = value
    }
    for (const area of allAreas)
      writeJson(join(path, areaFilePath(area, "manifest.json")), {
        methods: methodsByArea[area],
        events: eventsByArea[area],
      })
    return
  }
  if (name === "protocol/product/names.json") {
    const loaded = loadProductProtocol(path)
    const { names, meta, allAreas } = loaded
    change(names)
    const { nouns, methods, events, ...namesMeta } = names
    writeJson(join(path, PRODUCT_META_PATH), { ...meta, names: namesMeta })
    const nounsByArea = Object.fromEntries(allAreas.map((area) => [area, {}]))
    const methodsByArea = Object.fromEntries(allAreas.map((area) => [area, {}]))
    const eventsByArea = Object.fromEntries(allAreas.map((area) => [area, {}]))
    for (const [key, value] of Object.entries(nouns ?? {}))
      nounsByArea[value?.area ?? "desk"][key] = value
    for (const [key, value] of Object.entries(methods ?? {}))
      methodsByArea[value?.area ?? "desk"][key] = value
    for (const [key, value] of Object.entries(events ?? {}))
      eventsByArea[value?.area ?? "desk"][key] = value
    for (const area of allAreas)
      writeJson(join(path, areaFilePath(area, "names.json")), {
        nouns: nounsByArea[area],
        methods: methodsByArea[area],
        events: eventsByArea[area],
      })
    return
  }
  if (name === "protocol/product/method-facts.json") {
    const loaded = loadProductProtocol(path)
    const { factTable, meta, names, allAreas } = loaded
    change(factTable)
    const { methods, errorDetails, errorGroups, ...factsMeta } = factTable
    writeJson(join(path, PRODUCT_META_PATH), { ...meta, methodFacts: factsMeta })
    const methodsByArea = Object.fromEntries(allAreas.map((area) => [area, {}]))
    const detailsByArea = Object.fromEntries(allAreas.map((area) => [area, {}]))
    const groupsByArea = Object.fromEntries(allAreas.map((area) => [area, {}]))
    const existingDetailOwner = {}
    const existingGroupOwner = {}
    for (const area of allAreas) {
      const existing = JSON.parse(
        readFileSync(join(path, areaFilePath(area, "method-facts.json")), "utf8"),
      )
      for (const k of Object.keys(existing.errorDetails ?? {}))
        existingDetailOwner[k] = area
      for (const k of Object.keys(existing.errorGroups ?? {}))
        existingGroupOwner[k] = area
    }
    for (const [key, value] of Object.entries(methods ?? {}))
      methodsByArea[names.methods[key]?.area ?? "desk"][key] = value
    for (const [key, value] of Object.entries(errorDetails ?? {}))
      detailsByArea[existingDetailOwner[key] ?? "shared"][key] = value
    for (const [key, value] of Object.entries(errorGroups ?? {}))
      groupsByArea[existingGroupOwner[key] ?? "shared"][key] = value
    for (const area of allAreas)
      writeJson(join(path, areaFilePath(area, "method-facts.json")), {
        methods: methodsByArea[area],
        errorDetails: detailsByArea[area],
        errorGroups: groupsByArea[area],
      })
    return
  }
  if (name === "protocol/product/surface-hints.json") {
    const loaded = loadProductProtocol(path)
    const { surfaceHints, names, allAreas } = loaded
    change(surfaceHints)
    const hintsByArea = Object.fromEntries(allAreas.map((area) => [area, {}]))
    for (const [key, value] of Object.entries(surfaceHints ?? {}))
      hintsByArea[names.methods[key]?.area ?? "desk"][key] = value
    for (const area of allAreas)
      writeJson(join(path, areaFilePath(area, "surface-hints.json")), hintsByArea[area])
    return
  }
  const target = join(path, name)
  const value = JSON.parse(readFileSync(target, "utf8"))
  change(value)
  writeFileSync(target, JSON.stringify(value))
}
function generate(path, script, args = []) {
  return spawnSync(process.execPath, [`scripts/${script}.mjs`, ...args], {
    cwd: path,
    encoding: "utf8",
    timeout: 120_000,
    env: Object.fromEntries(
      Object.entries(process.env).filter(([name]) => !name.startsWith("NESSA_PROTOCOL_")),
    ),
  })
}
function unchanged(path, names, run) {
  const before = names.map((name) => readFileSync(join(path, name)))
  const result = run()
  assert.notEqual(result.status, 0, result.stdout)
  assert.equal(result.error, undefined)
  names.forEach((name, index) =>
    assert.deepEqual(readFileSync(join(path, name)), before[index], name),
  )
  return result
}

test("[CONTRACT-009|test|nothing-is-written] a refused manifest changes no generated file", () =>
  fixture((path) => {
    edit(path, "protocol/product/manifest.json", (manifest) => {
      delete manifest.sharedErrors.busy.meaning
    })
    const refused = unchanged(path, productOutputsWithSchemas, () =>
      generate(path, "generate-product-protocol"),
    )
    assert.match(refused.stderr, /Shared error busy must say on one line what it means/)
  }))

function contractFiles(path) {
  const crates = readdirSync(join(path, "crates")).filter(
    (name) => name.startsWith("nessa-contract-") || name === "nessa-product-values",
  )
  return new Map(
    crates.flatMap((crate) =>
      readdirSync(join(path, "crates", crate, "src")).map((file) => [
        `${crate}/${file}`,
        readFileSync(join(path, "crates", crate, "src", file), "utf8"),
      ]),
    ),
  )
}

test("[CONTRACT-023|test|a-method-changes-its-own-area-only] a new method leaves every other area's crate as it was", () =>
  fixture((path) => {
    const first = generate(path, "generate-product-protocol")
    assert.equal(first.status, 0, first.stderr)
    const before = contractFiles(path)
    edit(path, "protocol/product/v1.json", (schema) => {
      schema.$defs.FolderPeekParams = schema.$defs.FoldersListParams
    })
    edit(path, "protocol/product/manifest.json", ({ methods }) => {
      methods["folders.get"] = { ...methods["folders.list"], params: "FolderPeekParams" }
    })
    edit(path, "protocol/product/names.json", ({ methods }) => {
      methods["folders.get"] = {
        ...methods["folders.list"],
        client: "artifacts.getFolder",
      }
    })
    edit(path, "protocol/product/method-facts.json", ({ methods }) => {
      methods["folders.get"] = methods["folders.list"]
    })
    edit(path, "protocol/product/surface-hints.json", (hints) => {
      hints["folders.get"] = hints["folders.list"]
    })
    const second = generate(path, "generate-product-protocol")
    assert.equal(second.status, 0, second.stderr)
    const after = contractFiles(path)
    assert.ok(before.size > 20)
    assert.deepEqual([...after.keys()], [...before.keys()])
    assert.deepEqual(
      [...after]
        .filter(([file, text]) => before.get(file) !== text)
        .map(([file]) => file),
      ["nessa-contract-work/methods.rs", "nessa-contract-work/shapes.rs"],
    )
  }))

test("late generic Rust refusal preserves every artifact", () =>
  fixture((path) => {
    edit(path, "protocol/schemas/v1/common.json", (schema) => {
      schema.$defs.LateUnsupported = { type: "boolean" }
    })
    const result = unchanged(path, genericOutputs, () =>
      generate(path, "generate-protocol-types"),
    )
    assert.match(result.stderr, /Unsupported|unsupported/)
  }))
test("duplicate frame/common identity refuses before writes", () =>
  fixture((path) => {
    edit(path, "protocol/schemas/v1/frames.json", (schema) => {
      schema.$defs.GatewayError = { type: "boolean" }
    })
    const result = unchanged(path, genericOutputs, () =>
      generate(path, "generate-protocol-types"),
    )
    assert.match(result.stderr, /Ambiguous common\/frame schema definition/)
  }))
test("late product grammar refusal preserves schema and artifacts", () =>
  fixture((path) => {
    edit(path, "protocol/product/v1.json", (schema) => {
      schema.$defs.ConnectionReady.properties.methods.maxItems = 0
      schema.$defs.ConnectionReady.properties.protocol = {
        type: "string",
        const: "only",
      }
    })
    const result = unchanged(path, productOutputsWithSchemas, () =>
      generate(path, "generate-product-protocol"),
    )
    assert.match(result.stderr, /Unsupported wire schema/)
  }))
test("a method with no declared grant is refused before any artifact is written", () =>
  fixture((path) => {
    edit(path, "protocol/product/manifest.json", (manifest) => {
      delete manifest.methods["mcpServers.list"].grant
    })
    const result = unchanged(path, productOutputs, () =>
      generate(path, "generate-product-protocol"),
    )
    assert.match(result.stderr, /mcpServers\.list has no declared grant/)
  }))

test("[CONTRACT-025|test|a-method-without-an-answer] a method that does not name its answer is refused before any artifact is written", () =>
  fixture((path) => {
    for (const nothing of [undefined, null]) {
      edit(path, "protocol/product/manifest.json", (manifest) => {
        manifest.methods["gateway.getHealth"].result = nothing
      })
      const result = unchanged(path, productOutputs, () =>
        generate(path, "generate-product-protocol"),
      )
      assert.match(
        result.stderr,
        /Product method gateway\.getHealth must declare its result/,
      )
    }
  }))

test("a method whose answer names no definition is refused before any artifact is written", () =>
  fixture((path) => {
    edit(path, "protocol/product/manifest.json", (manifest) => {
      manifest.methods["gateway.getHealth"].result = "NoSuchDefinition"
    })
    const result = unchanged(path, productOutputs, () =>
      generate(path, "generate-product-protocol"),
    )
    assert.match(result.stderr, /NoSuchDefinition: unknown schema/)
  }))

test("a method with no surface entry is refused before any artifact is written", () =>
  fixture((path) => {
    edit(path, "protocol/product/manifest.json", (manifest) => {
      manifest.methods["example.extra"] = {
        params: null,
        grant: "machines.read",
        lane: "requests",
        result: "EmptyResult",
      }
    })
    edit(path, "protocol/product/method-facts.json", (facts) => {
      facts.methods["example.extra"] = { changes: false, repeat: "safe" }
    })
    edit(path, "protocol/product/names.json", ({ methods }) => {
      methods["example.extra"] = { ...methods["gateway.getHealth"] }
    })
    const result = unchanged(path, productOutputs, () =>
      generate(path, "generate-product-protocol"),
    )
    assert.match(
      result.stderr,
      /example\.extra has no CLI or MCP entry and is not excluded/,
    )
  }))

test("a method with no declared lane is refused before any artifact is written", () =>
  fixture((path) => {
    edit(path, "protocol/product/manifest.json", (manifest) => {
      delete manifest.methods["reviews.cancel"].lane
    })
    const result = unchanged(path, productOutputs, () =>
      generate(path, "generate-product-protocol"),
    )
    assert.match(result.stderr, /reviews\.cancel has no declared lane/)
  }))

test("a method in a lane the gateway does not have is refused", () =>
  fixture((path) => {
    edit(path, "protocol/product/manifest.json", (manifest) => {
      manifest.methods["reviews.cancel"].lane = "urgent"
    })
    const result = unchanged(path, productOutputs, () =>
      generate(path, "generate-product-protocol"),
    )
    assert.match(result.stderr, /reviews\.cancel has no declared lane/)
  }))

test("current supported generators publish complete outputs", () =>
  fixture((path) => {
    for (const script of ["generate-protocol-types", "generate-product-protocol"]) {
      const result = generate(path, script)
      assert.equal(result.status, 0, result.stderr)
    }
    for (const name of [...genericOutputs, ...productOutputs])
      assert.notEqual(readFileSync(join(path, name), "utf8"), "unpublished sentinel\n")
  }))

test("passive timing publishes changed phase values and their derived client floor", () =>
  fixture((path) => {
    edit(path, "protocol/product/v1.json", (schema) => {
      schema["x-passiveReadTiming"] = {
        readTimeoutMs: 61,
        deliveryTimeoutMs: 73,
      }
    })
    edit(path, "protocol/product/method-facts.json", (table) => {
      table.timeLimits.travelSeconds = 7
    })
    const result = generate(path, "generate-product-protocol")
    assert.equal(result.status, 0, result.stderr)
    const ts = readFileSync(
      join(path, "packages/nessa-client/src/generated/areas/shared/types.ts"),
      "utf8",
    )
    const rust = readFileSync(
      join(path, "crates/nessa-product-values/src/limits.rs"),
      "utf8",
    )
    assert.match(ts, /readTimeoutMs: 61/)
    assert.match(ts, /deliveryTimeoutMs: 73/)
    assert.match(ts, /minRequestTimeoutMs: 7134/)
    for (const [name, value] of [
      ["READ_TIMEOUT_MS", 61],
      ["DELIVERY_TIMEOUT_MS", 73],
      ["MIN_REQUEST_TIMEOUT_MS", 7134],
    ])
      assert.match(rust, new RegExp(`PASSIVE_${name}: u64 = ${value};`))
  }))

test("MCP App call timing publishes its parts, the client's deadline, and the gateway's values", () =>
  fixture((path) => {
    edit(path, "protocol/product/v1.json", (schema) => {
      schema["x-mcpAppCallTiming"] = {
        reviewDeadlineMs: 307,
        callTimeoutMs: 61,
        readTimeoutMs: 13,
        clientAllowanceMs: 11,
      }
    })
    const result = generate(path, "generate-product-protocol")
    assert.equal(result.status, 0, result.stderr)
    const ts = readFileSync(
      join(path, "packages/nessa-client/src/generated/areas/shared/types.ts"),
      "utf8",
    )
    const contract = readFileSync(
      join(path, "crates/nessa-product-values/src/limits.rs"),
      "utf8",
    )
    const published = ts.slice(ts.indexOf("export const mcpAppCallTiming"))
    assert.match(published, /reviewDeadlineMs: 307/)
    assert.match(published, /callTimeoutMs: 61/)
    assert.match(published, /readTimeoutMs: 13/)
    assert.match(published, /clientAllowanceMs: 11/)
    assert.match(published, /callDeadlineMs: 379/)
    assert.match(contract, /MCP_APP_REVIEW_DEADLINE_MS: u64 = 307;/)
    assert.match(contract, /MCP_APP_CALL_TIMEOUT_MS: u64 = 61;/)
    assert.match(contract, /MCP_APP_READ_TIMEOUT_MS: u64 = 13;/)
    assert.match(contract, /MCP_RESOURCE_TICKET_MS: u64 = \d+;/)
  }))

for (const [name, value] of [
  ["reviewDeadlineMs", undefined],
  ["reviewDeadlineMs", 0],
  ["callTimeoutMs", "60000"],
  ["callTimeoutMs", 1.5],
  ["readTimeoutMs", null],
  ["readTimeoutMs", 0],
  ["clientAllowanceMs", -1],
  ["clientAllowanceMs", 2_147_483_647],
  ["unknownMs", 1],
  ["readTimeoutMs", 60_001],
])
  test(`invalid MCP App call timing ${name} ${value} preserves unpublished artifacts`, () =>
    fixture((path) => {
      edit(path, "protocol/product/v1.json", (schema) => {
        schema["x-mcpAppCallTiming"][name] = value
      })
      const result = unchanged(path, productOutputsWithSchemas, () =>
        generate(path, "generate-product-protocol"),
      )
      assert.match(
        result.stderr,
        /Invalid MCP App call timing|unknown fields|deadline exceeds|outlasts a call/,
      )
    }))

test("MCP server rules publish the SDK's bounds to the client", () =>
  fixture((path) => {
    const result = generate(path, "generate-product-protocol")
    assert.equal(result.status, 0, result.stderr)
    const ts = readFileSync(
      join(path, "packages/nessa-client/src/generated/areas/shared/types.ts"),
      "utf8",
    )
    const published = ts.slice(ts.indexOf("export const mcpServerRules"))
    for (const [name, value] of [
      ["maxServers", 16],
      ["nameMaxBytes", 64],
      ["maxArgs", 64],
      ["argMaxBytes", 8192],
      ["environmentNameMaxBytes", 256],
    ])
      assert.match(published, new RegExp(`${name}: ${value},`))
  }))

for (const [rule, file, constant] of [
  [
    "maxServers",
    "nessa-agent-ports/src/agent_execution/mcp_servers/server.rs",
    "MAX_MCP_SERVERS",
  ],
  [
    "nameMaxBytes",
    "nessa-agent-ports/src/agent_execution/mcp_servers/server.rs",
    "MAX_MCP_SERVER_NAME_BYTES",
  ],
  [
    "maxArgs",
    "nessa-agent-ports/src/agent_execution/mcp_servers/server.rs",
    "MAX_MCP_SERVER_ARGS",
  ],
  [
    "argMaxBytes",
    "nessa-agent-ports/src/agent_execution/mcp_servers/server.rs",
    "MAX_MCP_SERVER_ARG_BYTES",
  ],
  [
    "environmentNameMaxBytes",
    "nessa-agent-ports/src/agent_execution/mcp_servers/launch.rs",
    "MAX_MCP_ENVIRONMENT_NAME_BYTES",
  ],
]) {
  test(`MCP server rule ${rule} changed in the SDK alone refuses to publish`, () =>
    fixture((path) => {
      const source = join(path, `crates/${file}`)
      const before = readFileSync(source, "utf8")
      const after = before.replace(
        new RegExp(`(pub const ${constant}: usize = )([0-9_]+);`),
        (_, head, value) => `${head}${Number(value.replaceAll("_", "")) + 1};`,
      )
      assert.notEqual(after, before)
      writeFileSync(source, after)
      const result = unchanged(path, productOutputsWithSchemas, () =>
        generate(path, "generate-product-protocol"),
      )
      assert.match(result.stderr, new RegExp(`x-mcpServerRules.${rule} drifted`))
    }))
  test(`MCP server rule ${rule} retyped in the schema alone refuses to publish`, () =>
    fixture((path) => {
      edit(path, "protocol/product/v1.json", (schema) => {
        schema["x-mcpServerRules"][rule] += 1
      })
      const result = unchanged(path, productOutputsWithSchemas, () =>
        generate(path, "generate-product-protocol"),
      )
      assert.match(result.stderr, new RegExp(`x-mcpServerRules.${rule} drifted`))
    }))
}
for (const [field, constant, old, replacement] of [
  ["minimum", "MIN_SECONDS", "1", "2"],
  ["maximum", "MAX_SECONDS", "4_294_967_295", "4_294_967_294"],
]) {
  test(`VM lifetime ${field} changed in its domain owner refuses stale publication`, () =>
    fixture((path) => {
      const source = join(
        path,
        "crates/nessa-conversation/src/domain/value_objects/vm_lifetime.rs",
      )
      const before = readFileSync(source, "utf8")
      const after = before.replace(
        `const ${constant}: u64 = ${old};`,
        `const ${constant}: u64 = ${replacement};`,
      )
      assert.notEqual(after, before)
      writeFileSync(source, after)
      const result = unchanged(path, productOutputsWithSchemas, () =>
        generate(path, "generate-product-protocol"),
      )
      assert.match(result.stderr, new RegExp(`VmLifetimeSeconds.${field} drifted`))
    }))
  test(`VM lifetime ${field} retyped in the schema refuses before writes`, () =>
    fixture((path) => {
      edit(path, "protocol/product/v1.json", (schema) => {
        schema.$defs.VmLifetimeSeconds[field] -= 1
      })
      const result = unchanged(path, productOutputsWithSchemas, () =>
        generate(path, "generate-product-protocol"),
      )
      assert.match(result.stderr, new RegExp(`VmLifetimeSeconds.${field} drifted`))
    }))
}

test("channel rules publish the gateway's bounds to the client", () =>
  fixture((path) => {
    const result = generate(path, "generate-product-protocol")
    assert.equal(result.status, 0, result.stderr)
    const ts = readFileSync(
      join(path, "packages/nessa-client/src/generated/areas/sessions/types.ts"),
      "utf8",
    )
    const published = ts.slice(ts.indexOf("export const channelRules"))
    for (const [name, value] of [
      ["maxChannels", 1000],
      ["maxNameChars", 80],
      ["maxNotesBytes", 8192],
      ["maxResources", 32],
      ["maxResourceBytes", 16384],
      ["maxPathBytes", 4096],
    ])
      assert.match(published, new RegExp(`${name}: ${value},`))
  }))

test("a channel rule changed in the gateway alone refuses to publish", () =>
  fixture((path) => {
    const source = join(
      path,
      "crates/nessa-conversation/src/domain/value_objects/channel.rs",
    )
    const before = readFileSync(source, "utf8")
    const after = before.replace(
      "pub const MAX_CHANNEL_NAME_CHARS: usize = 80;",
      "pub const MAX_CHANNEL_NAME_CHARS: usize = 81;",
    )
    assert.notEqual(after, before)
    writeFileSync(source, after)
    const result = unchanged(path, productOutputsWithSchemas, () =>
      generate(path, "generate-product-protocol"),
    )
    assert.match(result.stderr, /x-channelRules.maxNameChars drifted/)
  }))
test("a channel rule retyped in the schema alone refuses to publish", () =>
  fixture((path) => {
    edit(path, "protocol/product/v1.json", (schema) => {
      schema["x-channelRules"].maxResources += 1
    })
    const result = unchanged(path, productOutputsWithSchemas, () =>
      generate(path, "generate-product-protocol"),
    )
    assert.match(result.stderr, /x-channelRules.maxResources drifted/)
  }))

test("the Nessa relay changed in the protocol crate alone refuses to publish", () =>
  fixture((path) => {
    const source = join(path, "crates/nessa-protocol/src/relay.rs")
    const before = readFileSync(source, "utf8")
    const after = before.replace(
      'pub const DEFAULT_NATIVE_RELAY: &str = "relay.nessalabs.ai:443";',
      'pub const DEFAULT_NATIVE_RELAY: &str = "relay.example:443";',
    )
    assert.notEqual(after, before)
    writeFileSync(source, after)
    const result = unchanged(path, productOutputsWithSchemas, () =>
      generate(path, "generate-product-protocol"),
    )
    assert.match(result.stderr, /x-nessaRelay drifted/)
  }))
test("the Nessa relay retyped in the schema alone refuses to publish", () =>
  fixture((path) => {
    edit(path, "protocol/product/v1.json", (schema) => {
      schema["x-nessaRelay"] = "relay.example:443"
    })
    const result = unchanged(path, productOutputsWithSchemas, () =>
      generate(path, "generate-product-protocol"),
    )
    assert.match(result.stderr, /x-nessaRelay drifted/)
  }))

test("MCP server rules with an unknown field refuse to publish", () =>
  fixture((path) => {
    edit(path, "protocol/product/v1.json", (schema) => {
      schema["x-mcpServerRules"].unknown = 1
    })
    const result = unchanged(path, productOutputsWithSchemas, () =>
      generate(path, "generate-product-protocol"),
    )
    assert.match(result.stderr, /MCP server rules must name exactly/)
  }))

for (const [name, value] of [
  ["readTimeoutMs", undefined],
  ["readTimeoutMs", 0],
  ["readTimeoutMs", "10000"],
  ["deliveryTimeoutMs", -1],
  ["deliveryTimeoutMs", 1.5],
  ["deliveryTimeoutMs", 2_147_483_647],
  ["clientAllowanceMs", 5000],
])
  test(`invalid passive ${name} ${value} preserves unpublished artifacts`, () =>
    fixture((path) => {
      edit(path, "protocol/product/v1.json", (schema) => {
        schema["x-passiveReadTiming"][name] = value
      })
      const result = unchanged(path, productOutputsWithSchemas, () =>
        generate(path, "generate-product-protocol"),
      )
      assert.match(
        result.stderr,
        /Invalid passive read timing|deadline exceeds|unknown fields/,
      )
    }))

test("pairing owner changes derive auth constants and published shape before drift check", () =>
  fixture((path) => {
    edit(
      path,
      "crates/nessa-auth-pairing/src/domain/pairing/value_objects/wire-values.json",
      (values) => {
        values.identityBytes += 1
        values.deviceKeyBytes += 2
        values.manualCodeBytes += 3
      },
    )
    const values = JSON.parse(
      readFileSync(
        join(
          path,
          "crates/nessa-auth-pairing/src/domain/pairing/value_objects/wire-values.json",
        ),
        "utf8",
      ),
    )
    const result = generate(path, "generate-product-protocol")
    assert.equal(result.status, 0, result.stderr)
    const rust = readFileSync(
      join(
        path,
        "crates/nessa-auth-pairing/src/domain/pairing/value_objects/wire_values.rs",
      ),
      "utf8",
    )
    assert.match(rust, new RegExp(`IDENTITY_BYTES: usize = ${values.identityBytes};`))
    assert.match(rust, new RegExp(`DEVICE_KEY_BYTES: usize = ${values.deviceKeyBytes};`))
    assert.match(
      rust,
      new RegExp(`MANUAL_CODE_BYTES: usize = ${values.manualCodeBytes};`),
    )
    const publication = JSON.parse(
      readFileSync(join(path, "protocol/product/pairing-values.generated.json"), "utf8"),
    )
    assert.equal(publication.$defs.InvitationId.maxItems, values.identityBytes)
    assert.equal(publication.$defs.DeviceKey.maxItems, values.deviceKeyBytes)
    assert.equal(
      publication.$defs.ManualCodeDisplay.maxLength,
      values.manualCodeBytes + 1,
    )
    const product = loadProductProtocol(path).schema.$defs
    assert.equal(
      product.PairingsApproveParams.properties.invitationId.maxItems,
      values.identityBytes,
    )
    assert.equal(
      product.PairingsApproveParams.properties.deviceKey.minItems,
      values.deviceKeyBytes,
    )
    assert.equal(
      product.PairingsCreateResult.properties.code.maxLength,
      values.manualCodeBytes + 1,
    )
    const routes = readFileSync(
      join(path, "crates/nessa-contract-machines/src/shapes.rs"),
      "utf8",
    )
    assert.ok(routes.includes(`pub device_key: [u8; ${values.deviceKeyBytes}],`))
    assert.ok(routes.includes(`pub invitation_id: [u8; ${values.identityBytes}],`))
    assert.equal(generate(path, "generate-product-protocol", ["--check"]).status, 0)
    writeFileSync(
      join(
        path,
        "crates/nessa-auth-pairing/src/domain/pairing/value_objects/wire_values.rs",
      ),
      "stale publication\n",
    )
    const refused = unchanged(path, productOutputs, () =>
      generate(path, "generate-product-protocol", ["--check"]),
    )
    assert.match(refused.stderr, /Generated product protocol is stale/)
  }))

test("invalid pairing publication refuses every output before writes", () =>
  fixture((path) => {
    edit(
      path,
      "crates/nessa-auth-pairing/src/domain/pairing/value_objects/wire-values.json",
      (values) => {
        values.deviceKeyBytes = 0
      },
    )
    const refused = unchanged(path, productOutputsWithSchemas, () =>
      generate(path, "generate-product-protocol"),
    )
    assert.match(refused.stderr, /Invalid pairing owner publication/)
  }))

test("a view cursor publishes the schema to rust and typescript", () =>
  fixture((path) => {
    edit(path, "protocol/product/v1.json", (schema) => {
      schema.$defs.SessionViewCursor.properties.incarnation.minLength = 2
      schema.$defs.SessionViewCursor.properties.incarnation.maxLength = 9
      schema.$defs.SessionView.properties.transcriptState.enum = ["alpha", "beta"]
    })
    const result = generate(path, "generate-product-protocol")
    assert.equal(result.status, 0, result.stderr)
    const output = (name) => readFileSync(join(path, name), "utf8")
    const tsShared = output("packages/nessa-client/src/generated/areas/shared/types.ts")
    const tsSessions = output(
      "packages/nessa-client/src/generated/areas/sessions/types.ts",
    )
    const rust = output("crates/nessa-product-values/src/limits.rs")
    assert.match(tsShared, /maxViewCursorIncarnationLength = 9/)
    assert.match(rust, /MIN_VIEW_CURSOR_INCARNATION_CHARACTERS: usize = 2;/)
    assert.match(rust, /MAX_VIEW_CURSOR_INCARNATION_CHARACTERS: usize = 9;/)
    assert.match(rust, /DECIMAL_U64_PATTERN: &str =/)
    assert.match(rust, /MAX_DECIMAL_U64_CHARACTERS: usize = 20;/)
    assert.match(
      output("crates/nessa-contract-sessions/src/limits.rs"),
      /TRANSCRIPT_STATES: &\[&str\] = &\["alpha", "beta"\];/,
    )
    assert.match(tsSessions, /transcriptStates = \["alpha", "beta"\] as const/)
  }))
