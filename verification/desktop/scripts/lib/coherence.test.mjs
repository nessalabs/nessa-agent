import assert from "node:assert/strict"
import { test } from "node:test"
import {
  actionFindings,
  alignmentFindings,
  columns,
  markFindings,
  nearMisses,
  screenFindings,
  screensFor,
} from "../../../eval/desktop/coherence-measure.ts"
import { isUiSource } from "../../../../scripts/visual-review/ui-sources.mjs"

const row = (key, left, extra = {}) => ({
  key,
  text: `row ${key}`,
  box: { left: 100, right: 600, top: key * 40, bottom: key * 40 + 40 },
  label: { left, top: key * 40 + 10, right: left + 80, bottom: key * 40 + 30, lines: 1 },
  mark: null,
  actions: [],
  ...extra,
})

test("edges a few pixels apart are near misses; equal edges and indents are not", () => {
  const points = [129, 133, 135, 135.2, 161].map((x, at) => ({ x, text: `t${at}` }))
  assert.deepEqual(
    nearMisses(points).map((miss) => [miss.left.x, miss.right.x]),
    [
      [129, 133],
      [133, 135],
    ],
  )
  assert.deepEqual(
    nearMisses([
      { x: 100, text: "a" },
      { x: 100.4, text: "b" },
    ]),
    [],
  )
  assert.deepEqual(
    nearMisses([
      { x: 100, text: "a" },
      { x: 128, text: "b" },
    ]),
    [],
  )
  assert.equal(
    nearMisses([
      { x: 100, text: "a" },
      { x: 106, text: "b" },
    ]).length,
    1,
  )
  assert.equal(
    nearMisses([
      { x: 100, text: "a" },
      { x: 106.5, text: "b" },
    ]).length,
    0,
  )
})

test("only rows that share a column are compared", () => {
  const left = row(0, 48, { box: { left: 0, right: 240, top: 0, bottom: 40 } })
  const right = row(1, 50, { box: { left: 260, right: 600, top: 0, bottom: 40 } })
  assert.equal(columns([left, right]).length, 2)
  assert.deepEqual(alignmentFindings([left, right]), [])
  assert.equal(alignmentFindings([row(0, 48), row(1, 50)]).length, 1)
})

test("leading icons are held to the same edge", () => {
  const mark = (left) => ({ left, right: left + 16, top: 0, bottom: 16 })
  const found = alignmentFindings([
    row(0, 140, { mark: mark(103) }),
    row(1, 140, { mark: mark(105) }),
  ])
  assert.equal(found.length, 1)
  assert.match(found[0], /leading icon/)
})

test("an icon sits on the first line of a two-line row", () => {
  const two = row(0, 133, {
    label: { left: 133, top: 548, right: 176, bottom: 569, lines: 2 },
    mark: { left: 103, top: 561.5, right: 123, bottom: 581.5 },
  })
  assert.equal(markFindings([two]).length, 1)
  const onFirst = { ...two, mark: { left: 103, top: 549, right: 123, bottom: 569 } }
  assert.deepEqual(markFindings([onFirst]), [])
  const one = { ...two, label: { ...two.label, lines: 1 } }
  assert.deepEqual(markFindings([one]), [])
})

test("a row shows at most one action, and rows with the same actions are one finding", () => {
  const two = [{ name: "Rename" }, { name: "Remove" }]
  const rows = [0, 1, 2, 3].map((key) => row(key, 100, { actions: two }))
  const found = actionFindings(rows)
  assert.equal(found.length, 1)
  assert.match(found[0], /4 rows show 2 actions at rest \(Rename, Remove/)
  assert.deepEqual(actionFindings([row(0, 100, { actions: [{ name: "⋯" }] })]), [])
})

test("actions that appear on hover are reported once, as on hover", () => {
  const rest = [row(0, 100)]
  const hovered = [row(0, 100, { actions: [{ name: "Rename" }, { name: "Remove" }] })]
  const found = screenFindings({ rest, hovered })
  assert.equal(found.length, 1)
  assert.match(found[0], /on hover/)
  assert.deepEqual(screenFindings({ rest: hovered, hovered }).length, 1)
})

test("changed UI files pick the screens that show them and name the rest", () => {
  const screens = [
    { name: "teams", sources: ["src/desktop/teams/"] },
    { name: "workspace", sources: ["src/desktop/workspace/"] },
  ]
  const found = screensFor(
    [
      "src/desktop/teams/ui/team-page.tsx",
      "src/desktop/issues/ui/board.css",
      "src/desktop/teams/model/tree.ts",
      "crates/nessa-server/src/lib.rs",
      "README.md",
    ],
    screens,
    isUiSource,
  )
  assert.deepEqual(
    found.screens.map((screen) => screen.name),
    ["teams"],
  )
  assert.deepEqual(found.unshown, ["src/desktop/issues/ui/board.css"])
})

test("a view a screen never opens is unshown, not covered by its folder", async () => {
  const { screens } = await import("./coherence-screens.mjs")
  const found = screensFor(
    [
      "src/desktop/workspace/ui/channel-settings/channel-settings.tsx",
      "src/desktop/workspace/ui/session-list/session-list.tsx",
      "src/desktop/settings/ui/linked-devices-tab.tsx",
      "src/desktop/ui/connecting-splash.tsx",
    ],
    screens,
    isUiSource,
  )
  assert.deepEqual(
    found.screens.map((screen) => screen.name),
    ["workspace"],
  )
  assert.deepEqual(found.unshown, [
    "src/desktop/workspace/ui/channel-settings/channel-settings.tsx",
    "src/desktop/settings/ui/linked-devices-tab.tsx",
    "src/desktop/ui/connecting-splash.tsx",
  ])
})

test("the setup picker and a browser tab are shown by their own screens", async () => {
  const { screens } = await import("./coherence-screens.mjs")
  const found = screensFor(
    [
      "src/onboarding/ui/onboarding.tsx",
      "src/onboarding/ui/setup-gate.tsx",
      "src/desktop/browser/browser-surface.tsx",
    ],
    screens,
    isUiSource,
  )
  assert.deepEqual(
    found.screens.map((screen) => screen.name),
    ["project-browser-tab", "setup-agent-picker"],
  )
  assert.deepEqual(found.unshown, [])
})
