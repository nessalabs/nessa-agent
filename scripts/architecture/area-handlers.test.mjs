import assert from "node:assert/strict"
import test from "node:test"
import { AREAS, areaHandlerFailures } from "./area-handlers.mjs"

const nonAreaList = (...methods) => `
pub(super) const fn answered_by_an_area(method: ProductMethod) -> bool {
    !matches!(
        method,
        ${methods.map((method) => `ProductMethod::${method}`).join("\n            | ")}
    )
}
`

const failuresOf = (
  area,
  { nonArea = ["ConnectionGet", "FoldersList"], waiting = {}, base, file } = {},
) =>
  areaHandlerFailures(
    new Map([
      [AREAS, nonAreaList(...nonArea)],
      [file ?? "crates/gate-people/src/groups.rs", area],
    ]),
    ["crates/gate-people"],
    waiting,
    ["P"],
    base,
  )

const only = (failures, pattern) => {
  assert.equal(failures.length, 1, failures.join("\n"))
  assert.match(failures[0], pattern)
}

const handler = (method) => `impl Handle<${method}> for Area {}`

test("[BORDER-012] a handler routed through Areas passes", () => {
  assert.deepEqual(failuresOf(handler("GroupsList")), [])
})

test("[BORDER-012] a handler written or registered for a non-area method is refused", () => {
  for (const area of [
    handler("FoldersList"),
    handler("methods::FoldersList"),
    handler("::nessa_contract_work::methods::FoldersList"),
    handler("\n    methods::FoldersList,\n"),
    "Routes::new().on::<FoldersList, _>(&area)",
    "Routes::new().on_within::<\n    methods::FoldersList,\n    _,\n>(&area, LONG)",
  ])
    only(
      failuresOf(area),
      /^crates\/gate-people\/src\/groups\.rs: FoldersList has a handler here.*answered_by_an_area/,
    )
})

test("[BORDER-012] handlers written by a macro are refused, for their names can't be read", () => {
  only(
    failuresOf("macro_rules! all { ($m:ident) => { impl Handle<$m> for Area {} } }"),
    /\$m has a handler here/,
  )
})

test("[BORDER-012] the names in an answers! table are read, and only its own rules may use a macro", () => {
  const rules =
    "macro_rules! answers { ($($m:ident => $f:path,)+) => { $(impl Handle<$m> for Area {})+ } }"
  const table = (method) => `${rules}\nanswers! { Area { ${method} => list, } }`
  assert.deepEqual(failuresOf(table("GroupsList")), [])
  only(failuresOf(table("FoldersList")), /FoldersList has a handler here/)
  only(failuresOf(`${rules} ${handler("FoldersList")}`), /FoldersList has a handler here/)
  only(
    failuresOf(
      `${rules} macro_rules! more { ($m:ident) => { impl Handle<$m> for A {} } }`,
    ),
    /\$m has a handler here/,
  )
})

test("[BORDER-012] a comment, a text and a file outside the area's source don't count", () => {
  assert.deepEqual(failuresOf(`// ${handler("FoldersList")}`), [])
  assert.deepEqual(failuresOf(`const A: &str = "${handler("FoldersList")}";`), [])
  for (const file of ["crates/gate-people/tests/it.rs", "crates/gate-people-2/src/a.rs"])
    assert.deepEqual(failuresOf(handler("FoldersList"), { file }), [])
  const commented = `
pub(super) const fn answered_by_an_area(method: ProductMethod) -> bool {
    !matches!(
        method,
        ProductMethod::ConnectionGet
            // | ProductMethod::FoldersList
    )
}
`
  assert.deepEqual(
    areaHandlerFailures(
      new Map([
        [AREAS, commented],
        ["crates/gate-people/src/groups.rs", handler("FoldersList")],
      ]),
      ["crates/gate-people"],
      {},
      ["P"],
      undefined,
    ),
    [],
  )
})

test("[BORDER-012] a handler that waits passes until it is connected or gone", () => {
  const waiting = { FoldersList: "P" }
  assert.deepEqual(failuresOf(handler("FoldersList"), { waiting }), [])
  only(failuresOf("", { waiting }), /FoldersList is connected or gone/)
  only(
    failuresOf(handler("FoldersList"), { waiting, nonArea: ["ConnectionGet"] }),
    /FoldersList is connected or gone/,
  )
  only(
    failuresOf(handler("FoldersList"), { waiting: { FoldersList: "Z" } }),
    /must name the piece/,
  )
})

test("[BORDER-012] the handlers that wait only become fewer", () => {
  const waiting = { FoldersList: "P" }
  const since = (base) => failuresOf(handler("FoldersList"), { waiting, base })
  assert.deepEqual(since({ FoldersList: "P", GroupsMove: "P" }), [])
  only(since({}), /FoldersList was added to the list, which only shrinks/)
  assert.equal(
    areaHandlerFailures(
      new Map([
        [AREAS, nonAreaList("ConnectionGet", "constructor")],
        ["crates/gate-people/src/a.rs", handler("constructor")],
      ]),
      ["crates/gate-people"],
      { constructor: "P" },
      ["P"],
      {},
    ).length,
    1,
  )
})

test("[BORDER-012] a list that can't be read fails instead of passing", () => {
  const read = (source) =>
    areaHandlerFailures(new Map([[AREAS, source]]), [], {}, ["P"], undefined)
  for (const source of ["", nonAreaList(), nonAreaList("A") + nonAreaList("B")])
    only(read(source), /no one list of non-area methods/)
})
