import assert from "node:assert/strict"
import { test } from "node:test"
import {
  actionFindings,
  alignmentFindings,
  codeFindings,
  crumbFindings,
  markFindings,
  screenFindings,
  type MeasuredRow,
} from "../desktop/coherence-measure.ts"

function row(mark: MeasuredRow["mark"], markIsTile = true): MeasuredRow {
  return {
    key: 0,
    box: { left: 0, top: 0, right: 300, bottom: 60 },
    text: "Two line row",
    label: { left: 60, top: 12, right: 280, bottom: 28, lines: 2, blockBottom: 46 },
    mark,
    markIsTile,
    actions: [],
    inDialog: false,
  }
}

test("an icon on the first line of a two-line row passes", () => {
  assert.deepEqual(
    markFindings([row({ left: 20, top: 12, right: 36, bottom: 28 }, false)]),
    [],
  )
})

test("a small icon centred on both lines is off its first line", () => {
  const found = markFindings([row({ left: 20, top: 21, right: 36, bottom: 37 }, false)])
  assert.equal(found.length, 1)
  assert.match(found[0] ?? "", /off its first line/)
})

test("a tile that frames every line passes when centred on the text block", () => {
  assert.deepEqual(markFindings([row({ left: 10, top: 9, right: 46, bottom: 49 })]), [])
})

test("a tile that frames every line but sits off their middle is found", () => {
  const found = markFindings([row({ left: 10, top: 0, right: 46, bottom: 46 })])
  assert.equal(found.length, 1)
  assert.match(found[0] ?? "", /centre the tile/)
})

test("a bare icon as tall as the text block is still held to the first line", () => {
  const found = markFindings([row({ left: 10, top: 9, right: 46, bottom: 49 }, false)])
  assert.equal(found.length, 1)
  assert.match(found[0] ?? "", /off its first line/)
})

test("a centred tile a little shorter than the text block still frames it", () => {
  assert.deepEqual(markFindings([row({ left: 10, top: 13, right: 46, bottom: 45 })]), [])
})

test("a tile that misses the last line is held to the first line", () => {
  const found = markFindings([row({ left: 10, top: 12, right: 46, bottom: 34 })])
  assert.equal(found.length, 1)
  assert.match(found[0] ?? "", /off its first line/)
})

const tools = (
  inDialog: boolean,
  names: readonly string[],
  icon = true,
): MeasuredRow => ({
  ...row(null),
  inDialog,
  actions: names.map((name) => ({ name, icon })),
})

test("a row in a dialog may show two icon tools", () => {
  assert.deepEqual(
    actionFindings([tools(true, ["Copy path", "Choose another copy"])]),
    [],
  )
})

test("a list row with two icon tools is found", () => {
  assert.equal(
    actionFindings([tools(false, ["Copy path", "Choose another copy"])]).length,
    1,
  )
})

test("a row whose two actions belong together may show both, and no more", () => {
  const paired = (names: readonly string[]) =>
    actionFindings([{ ...tools(false, names, false), paired: true }])
  assert.deepEqual(paired(["Decline", "Accept"]), [])
  assert.equal(paired(["Decline", "Accept", "Later"]).length, 1)
})

test("an action whose name has a comma counts once", () => {
  assert.match(
    actionFindings([tools(false, ["Move up, first", "Remove"])])[0] ?? "",
    /shows 2 actions/,
  )
})

test("a dialog row with two text actions or three icons is found", () => {
  assert.equal(actionFindings([tools(true, ["Rename", "Remove"], false)]).length, 1)
  assert.equal(actionFindings([tools(true, ["a", "b", "c"])]).length, 1)
})

test("a comma in an action's name does not count as another action", () => {
  assert.match(
    actionFindings([tools(false, ["Pick after, in minutes", "Remove"])])[0] ?? "",
    /shows 2 actions/,
  )
})

test("a card's tile is held to its title and subtext like a row's", () => {
  const card: MeasuredRow = {
    key: 0,
    box: { left: 0, top: 0, right: 700, bottom: 56 },
    text: "Your Claude login expired",
    label: { left: 58, top: 3.5, right: 240, bottom: 20.5, lines: 2, blockBottom: 39.5 },
    mark: { left: 12, top: 0, right: 46, bottom: 34 },
    markIsTile: true,
    actions: [],
    inDialog: false,
  }
  const found = screenFindings({ rest: [], tiles: [card] })
  assert.equal(found.length, 1)
  assert.match(found[0] ?? "", /centre the tile/)
  const fixed = {
    ...card,
    label: { ...card.label, top: 0.5, bottom: 17.5, blockBottom: 33.5 },
  }
  assert.deepEqual(screenFindings({ rest: [], tiles: [fixed] }), [])
})

function sidebarRow(key: number, left: number, width: number): MeasuredRow {
  const top = key * 31
  return {
    ...row({ left, top: top + 7, right: left + width, bottom: top + 23 }),
    key,
    box: { left: 16, top, right: 232, bottom: top + 30 },
    label: {
      left: 56,
      top: top + 6,
      right: 120,
      bottom: top + 24,
      lines: 1,
      blockBottom: top + 24,
    },
  }
}

test("icons of two widths on one centre line pass", () => {
  assert.deepEqual(
    screenFindings({
      rest: [sidebarRow(0, 27.5, 15), sidebarRow(1, 24, 22)],
      hovered: [],
    }),
    [],
  )
})

test("icons that share neither a left edge nor a centre line are found", () => {
  const found = screenFindings({
    rest: [sidebarRow(0, 26, 15), sidebarRow(1, 24, 22)],
    hovered: [],
  })
  assert.equal(found.length, 1)
  assert.match(found[0] ?? "", /leading icon .* starts at 24 px/)
})

test("a breadcrumb whose first step starts on the page's column passes", () => {
  assert.deepEqual(crumbFindings([{ text: "Plugins", x: 488, column: 488 }]), [])
})

test("a breadcrumb whose first step starts 6 px inside the column is found", () => {
  const found = crumbFindings([{ text: "Plugins", x: 494, column: 488 }])
  assert.equal(found.length, 1)
  assert.match(
    found[0] ?? "",
    /"Plugins" starts at 494 px and the page's column at 488 px: 6 px apart/,
  )
})

test("a breadcrumb set clearly apart from the column is not a near miss", () => {
  assert.deepEqual(crumbFindings([{ text: "Plugins", x: 500, column: 488 }]), [])
  assert.deepEqual(crumbFindings([{ text: "Plugins", x: 488.4, column: 488 }]), [])
})

test("screen findings include a breadcrumb near miss", () => {
  const found = screenFindings({
    rest: [],
    crumbs: [{ text: "Plugins", x: 482, column: 488 }],
  })
  assert.equal(found.length, 1)
  assert.match(found[0] ?? "", /breadcrumb's first step/)
})

test("a code block that draws a second background is found on its screen", () => {
  assert.deepEqual(codeFindings([]), [])
  const found = screenFindings({ rest: [], code: ["let a = 1"] })
  assert.equal(found.length, 1)
  assert.match(found[0] ?? "", /"let a = 1" draws a second background/)
})

test("icons of two widths line up on one centre, also beside a second column", () => {
  const icon = (left: number, right: number) => row({ left, top: 12, right, bottom: 42 })
  const second = {
    ...icon(220, 256),
    label: { ...icon(0, 0).label, left: 280, right: 300 },
  }
  assert.deepEqual(alignmentFindings([icon(20, 56), icon(23, 53), second]), [])
  const found = alignmentFindings([icon(20, 56), icon(24, 54), second])
  assert.equal(found.length, 1)
  assert.match(found[0] ?? "", /leading icon .* 4 px apart/)
})

test("an icon off its neighbour is found whatever wider tile shares the column", () => {
  const icon = (left: number, right: number) => row({ left, top: 12, right, bottom: 42 })
  const rows = [icon(20, 56), icon(30, 46), icon(33, 49)]
  for (const each of [rows, rows.toReversed()]) {
    const found = alignmentFindings(each)
    assert.equal(found.length, 1)
    assert.match(found[0] ?? "", /30 px .* 33 px: 3 px apart/)
  }
})

test("a wider tile half a pixel away does not hide an icon off its neighbour", () => {
  const icon = (left: number, right: number) => row({ left, top: 12, right, bottom: 42 })
  const rows = [icon(20, 44), icon(20.5, 52.5), icon(24.5, 48.5)]
  for (const each of [rows, rows.toReversed()])
    assert.equal(alignmentFindings(each).length, 1)
})
