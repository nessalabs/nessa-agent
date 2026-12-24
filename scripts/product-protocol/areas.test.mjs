import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { test } from "node:test"

import {
  byEitherName,
  eventAreas,
  placedByHand,
  productAreas,
  shapeAreas,
  SHARED,
} from "./areas.mjs"
import { contractSource, sharedContractSource } from "./outputs.mjs"
import { rustContract } from "./rust-contract.mjs"

const object = (properties = {}) => ({ type: "object", properties, required: [] })
const ref = (name) => ({ $ref: `#/$defs/${name}` })

const world = (change = {}) => ({
  defs: {
    Folder: object({ owner: ref("Owner") }),
    Team: object({ owner: ref("Owner") }),
    Owner: object({ kind: ref("OwnerKind") }),
    OwnerKind: { type: "string", enum: ["person"] },
    Told: object({ part: ref("Part") }),
    Part: object(),
    ...change.defs,
  },
  methods: {
    "folders.list": { params: null, result: "Folder" },
    "team.list": { params: null, result: "Team" },
    ...change.methods,
  },
  events: { "folder.told": "Told", ...change.events },
  names: {
    methods: {
      "folders.list": { area: "work" },
      "team.list": { area: "people" },
      ...change.areas,
    },
    events: { "folder.told": { area: "work" } },
  },
  errorEnums: { "folders.list": [], "team.list": [] },
  errorDetails: {},
  declared: change.declared ?? {},
})

test("[CONTRACT-023|test|one-area-or-shared] a shape is in the area that uses it, or shared by two", () => {
  assert.deepEqual(shapeAreas(world()), {
    Folder: "work",
    Team: "people",
    Owner: SHARED,
    OwnerKind: SHARED,
    Told: "work",
    Part: "work",
  })
})

test("[CONTRACT-023|test|unused-shape-has-a-place] a shape no method or event uses is placed by hand", () => {
  const defs = {
    Alone: object({ part: ref("Part"), inner: ref("Inner") }),
    Inner: object(),
  }
  assert.throws(() => shapeAreas(world({ defs })), /No method or event uses Alone/)
  const placed = (area) => shapeAreas(world({ defs, declared: { Alone: area } }))
  assert.equal(placed("desk").Alone, "desk")
  assert.equal(placed("desk").Part, SHARED)
  assert.equal(placed("desk").Inner, "desk")
  assert.equal(placed(SHARED).Inner, SHARED)
})

test("[CONTRACT-023|test|no-second-place] a hand-made place that says nothing new is refused", () => {
  for (const declared of [{ Folder: "desk" }, { Folder: "work" }, { Owner: SHARED }])
    assert.throws(
      () => shapeAreas(world({ declared })),
      /has its place without areas\.json/,
    )
  assert.throws(() => shapeAreas(world({ declared: { Gone: "work" } })), /names no shape/)
  assert.equal(shapeAreas(world({ declared: { Told: SHARED } })).Part, SHARED)
  assert.throws(() => placedByHand({ nowhere: ["A"] }, "shape"), /not an area/)
  assert.throws(() => placedByHand({ work: ["A"], desk: ["A"] }, "shape"), /twice/)
})

test("[CONTRACT-023|test|every-limit-has-a-place] a limit needs a place and a place needs its limit", () => {
  const contract = (limits) =>
    rustContract({ defs: {}, areas: {}, limits, events: {}, errorEnums: {} })
  const limit = "pub const MAX_A: usize = 1;\n"
  assert.throws(() => contract({}).limit(limit), /does not place the limit MAX_A/)
  assert.throws(() => contract({ MAX_A: "work" }).limit(limit + limit), /Not one limit/)
  assert.throws(
    () => contract({ MAX_A: "work" }).files({ methods: {} }),
    /places no limit MAX_A/,
  )
})

test("[CONTRACT-023|test|areas-stay-apart] no area's contract names another area's", () => {
  const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8")
  for (const area of [SHARED, ...productAreas]) {
    const source = area === SHARED ? sharedContractSource : contractSource(area)
    const files = area === SHARED ? ["shapes"] : ["shapes", "methods"]
    for (const file of files)
      assert.doesNotMatch(read(`${source}/${file}.rs`), /nessa_contract_/, area)
  }
})

test("[CONTRACT-023|test|connection-events-are-shared] an event is its area's, unless areas.json shares it", () => {
  const { events, names } = world()
  const placed = (declared) => eventAreas({ events, names, declared })
  assert.deepEqual(placed({}), { "folder.told": "work" })
  assert.deepEqual(placed({ "folder.told": SHARED }), { "folder.told": SHARED })
  assert.throws(() => placed({ "folder.told": "desk" }), /not an event to share/)
  assert.throws(() => placed({ gone: SHARED }), /not an event to share/)
})

test("[RENAME-002|test|areas] a method and an event are found by today's name and by the new one", () => {
  const method = { name: "folders.list", area: "work" }
  const event = { name: "folders.told", area: "work" }
  const { methods, events, areas } = byEitherName({
    areas: { work: {} },
    methods: { "folders.list": method },
    events: { "folder.told": event },
  })
  assert.deepEqual(methods, { "folders.list": method, "folders.list": method })
  assert.deepEqual(events, { "folder.told": event, "folders.told": event })
  assert.deepEqual(areas, { work: {} })
})
