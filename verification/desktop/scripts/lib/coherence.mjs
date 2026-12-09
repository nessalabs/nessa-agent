import { isUiSource } from "../../../../scripts/visual-review/ui-sources.mjs"

export const EDGE_SAME = 0.5
export const EDGE_NEAR = 6
export const LINE_SLACK = 2

const round = (value) => Math.round(value * 2) / 2

export function nearMisses(points, { same = EDGE_SAME, near = EDGE_NEAR } = {}) {
  const byEdge = new Map()
  for (const point of points) {
    const edge = round(point.x)
    if (!byEdge.has(edge)) byEdge.set(edge, point.text)
  }
  const edges = [...byEdge.keys()].sort((a, b) => a - b)
  const misses = []
  for (let at = 1; at < edges.length; at += 1) {
    const gap = edges[at] - edges[at - 1]
    if (gap > same && gap <= near)
      misses.push({
        left: { x: edges[at - 1], text: byEdge.get(edges[at - 1]) },
        right: { x: edges[at], text: byEdge.get(edges[at]) },
        gap,
      })
  }
  return misses
}

const quoted = (text) => JSON.stringify(text)

export function columns(rows) {
  const groups = []
  for (const row of [...rows].sort((a, b) => a.box.left - b.box.left)) {
    const group = groups.find((each) =>
      each.some(
        (other) => other.box.left < row.box.right && row.box.left < other.box.right,
      ),
    )
    if (group) group.push(row)
    else groups.push([row])
  }
  return groups
}

export function alignmentFindings(rows) {
  return columns(rows).flatMap(columnAlignment)
}

function columnAlignment(rows) {
  const say = (what) => (miss) =>
    `${what} of ${quoted(miss.left.text)} starts at ${miss.left.x} px and of ${quoted(miss.right.text)} at ${miss.right.x} px: ${miss.gap} px apart, so they read as misaligned rather than as two columns`
  return [
    ...nearMisses(rows.map((row) => ({ x: row.label.left, text: row.text }))).map(
      say("the text"),
    ),
    ...nearMisses(
      rows.filter((row) => row.mark).map((row) => ({ x: row.mark.left, text: row.text })),
    ).map(say("the leading icon")),
  ]
}

export function markFindings(rows) {
  return rows
    .filter((row) => row.mark && row.label.lines > 1)
    .flatMap((row) => {
      const mark = (row.mark.top + row.mark.bottom) / 2
      const line = (row.label.top + row.label.bottom) / 2
      const off = round(Math.abs(mark - line))
      return off > LINE_SLACK
        ? [
            `${quoted(row.text)} has ${row.label.lines} lines and its leading icon sits ${off} px off its first line: put the icon on the first line, as every one-line row has it`,
          ]
        : []
    })
}

export function actionFindings(rows, when = "at rest") {
  const groups = new Map()
  for (const row of rows) {
    if (row.actions.length < 2) continue
    const names = row.actions.map((action) => action.name).join(", ")
    const group = groups.get(names) ?? []
    group.push(row.text)
    groups.set(names, group)
  }
  return [...groups].map(
    ([names, texts]) =>
      `${texts.length} ${texts.length === 1 ? "row shows" : "rows show"} ${names.split(", ").length} actions ${when} (${names}; ${texts.slice(0, 3).map(quoted).join(", ")}${texts.length > 3 ? ", …" : ""}): a row shows at most one, its ⋯ menu, and the rest go inside it`,
  )
}

export function screenFindings({ rest, hovered = [] }) {
  return [
    ...new Set([
      ...alignmentFindings(rest),
      ...markFindings(rest),
      ...actionFindings(rest),
      ...actionFindings(
        hovered.filter(
          (row) =>
            row.actions.length >
            (rest.find((other) => other.key === row.key)?.actions.length ?? 0),
        ),
        "on hover",
      ),
    ]),
  ]
}

export function screensFor(changed, screens) {
  const ui = changed.filter(isUiSource)
  const owns = (screen, path) => screen.sources.some((source) => path.startsWith(source))
  return {
    screens: screens.filter((screen) => ui.some((path) => owns(screen, path))),
    unshown: ui.filter((path) => !screens.some((screen) => owns(screen, path))),
  }
}

export function collectRows({ scope = null, kept = false } = {}) {
  const ROW =
    "[role=listitem], [role=option], [role=treeitem], [role=row], li, [data-row]"
  const CONTROL = "button, a[href], [role=button], input, select, textarea"
  const root = scope ? document.querySelector(scope) : document.body
  if (!root) return []
  const shown = (element, until) => {
    for (let at = element; at && at !== until.parentElement; at = at.parentElement) {
      const style = getComputedStyle(at)
      if (style.visibility === "hidden" || style.display === "none") return false
      if (Number(style.opacity) < 0.05) return false
    }
    const box = element.getBoundingClientRect()
    return box.width >= 4 && box.height >= 4
  }
  const disclosure = (control) =>
    control.hasAttribute("aria-expanded") && !control.hasAttribute("aria-haspopup")
  const box = (rect) => ({
    left: +rect.left.toFixed(1),
    top: +rect.top.toFixed(1),
    right: +rect.right.toFixed(1),
    bottom: +rect.bottom.toFixed(1),
  })
  const viewport = { width: innerWidth, height: innerHeight }
  const rowLike = (element) => {
    const rect = element.getBoundingClientRect()
    return rect.height >= 20 && rect.height <= 96 && rect.width >= rect.height * 3
  }
  const repeated = new Set()
  for (const parent of root.querySelectorAll("*")) {
    const kinds = new Map()
    for (const child of parent.children) {
      if (!child.className || typeof child.className !== "string") continue
      const kind = `${child.tagName}.${child.className}`
      if (!kinds.has(kind)) kinds.set(kind, [])
      kinds.get(kind).push(child)
    }
    for (const same of kinds.values())
      if (same.length >= 2 && same.every(rowLike))
        same.forEach((child) => repeated.add(child))
  }
  const on = (row, rect) => {
    const x = Math.min(Math.max(rect.left + 12, 0), viewport.width - 1)
    const y = Math.min(Math.max((rect.top + rect.bottom) / 2, 0), viewport.height - 1)
    const hit = document.elementFromPoint(x, y)
    return Boolean(hit && (row.contains(hit) || hit.contains(row)))
  }
  const ROLE_ROW = "[role=listitem], [role=option], [role=treeitem], [role=row]"
  const found = kept
    ? []
    : [...new Set([...root.querySelectorAll(ROW), ...repeated])].filter((row) => {
        const rect = row.getBoundingClientRect()
        return (
          shown(row, root) &&
          rect.bottom > 0 &&
          rect.top < viewport.height &&
          rect.right > 0 &&
          rect.left < viewport.width &&
          !row.closest("[role=menu]") &&
          (row.matches(ROLE_ROW) || rowLike(row)) &&
          on(row, rect)
        )
      })
  if (!kept) {
    for (const old of document.querySelectorAll("[data-coherence-row]"))
      old.removeAttribute("data-coherence-row")
    found.forEach((row, index) => row.setAttribute("data-coherence-row", String(index)))
  }
  const rows = [...document.querySelectorAll("[data-coherence-row]")].sort(
    (a, b) => Number(a.dataset.coherenceRow) - Number(b.dataset.coherenceRow),
  )
  const rowSet = new Set(rows)
  const rowOf = (element) => {
    for (let at = element; at; at = at.parentElement) if (rowSet.has(at)) return at
    return null
  }
  const own = (row, element) => rowOf(element) === row
  return rows.flatMap((row) => {
    const index = Number(row.dataset.coherenceRow)
    const width = row.getBoundingClientRect().width
    const controls = [
      ...new Set(
        [...row.querySelectorAll(CONTROL)]
          .filter((control) => own(row, control) && shown(control, row))
          .map((control) => {
            const segmented = control.closest('[data-slot="segmented-control"]')
            return segmented && own(row, segmented) ? segmented : control
          }),
      ),
    ]
    const main = (control) => control.getBoundingClientRect().width >= width * 0.5
    const actions = controls.filter((control) => !main(control) && !disclosure(control))
    const skipped = (node) =>
      actions.some((control) => control.contains(node)) ||
      controls.some((control) => disclosure(control) && control.contains(node))
    const markish = [...row.querySelectorAll("*")].find((element) => {
      const rect = element.getBoundingClientRect()
      if (rect.width > 40 || rect.height > 40 || rect.width < 8 || rect.height < 8)
        return false
      if (!own(row, element) || skipped(element) || !shown(element, row)) return false
      if (element.matches("svg, img, canvas, [role=img], [data-slot=avatar]")) return true
      const text = element.textContent.trim()
      const style = getComputedStyle(element)
      return (
        element.children.length === 0 &&
        text.length > 0 &&
        text.length <= 2 &&
        (style.backgroundColor !== "rgba(0, 0, 0, 0)" ||
          style.backgroundImage !== "none" ||
          style.borderTopWidth !== "0px")
      )
    })
    const walker = document.createTreeWalker(row, NodeFilter.SHOW_TEXT)
    const texts = []
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const parent = node.parentElement
      if (!parent || !own(row, parent) || skipped(parent)) continue
      if (markish && markish.contains(parent)) continue
      if (node.textContent.trim().length < 2 || !shown(parent, row)) continue
      const range = document.createRange()
      range.selectNodeContents(node)
      const rects = [...range.getClientRects()].filter((rect) => rect.width > 0)
      if (rects.length) texts.push({ node, rects })
    }
    if (!texts.length) return []
    const first = texts[0]
    const label = first.rects[0]
    const column = texts
      .flatMap((text) => text.rects)
      .filter((rect) => Math.abs(rect.left - label.left) <= 2)
    const tops = new Set(column.map((rect) => Math.round(rect.top)))
    const mark = markish?.getBoundingClientRect()
    return [
      {
        key: index,
        box: box(row.getBoundingClientRect()),
        text: first.node.textContent.trim().slice(0, 40),
        label: { ...box(label), lines: tops.size },
        mark: mark && mark.right <= label.left + 1 ? box(mark) : null,
        actions: actions.map((control) => ({
          name: (control.textContent.trim() || control.getAttribute("aria-label") || "")
            .trim()
            .slice(0, 30),
        })),
      },
    ]
  })
}
