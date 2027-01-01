export const EDGE_SAME = 0.5
export const EDGE_NEAR = 6
export const LINE_SLACK = 2

export type Box = {
  readonly left: number
  readonly top: number
  readonly right: number
  readonly bottom: number
}

export type LabelBox = Box & {
  readonly lines: number
  readonly blockBottom: number
}

export type RowAction = {
  readonly name: string
  readonly icon: boolean
}

export type MeasuredRow = {
  readonly key: number
  readonly box: Box
  readonly text: string
  readonly label: LabelBox
  readonly mark: Box | null
  readonly markIsTile?: boolean
  readonly actions: readonly RowAction[]
  readonly inDialog: boolean
  readonly paired?: boolean
}

export type NearMiss = {
  readonly left: { readonly x: number; readonly text: string }
  readonly right: { readonly x: number; readonly text: string }
  readonly gap: number
}

export type MeasuredCrumb = {
  readonly text: string
  readonly x: number
  readonly column: number
}

export type CoherenceScreen = {
  readonly name: string
  readonly page: string
  readonly ready: string
  readonly size: { readonly width: number; readonly height: number }
  readonly scope?: string
  readonly sources?: readonly string[]
  readonly open?: (page: import("playwright").Page) => Promise<void>
  readonly check?: (page: import("playwright").Page) => Promise<readonly string[]>
}

const round = (value: number): number => Math.round(value * 2) / 2
const quoted = (text: string): string => JSON.stringify(text)

export function nearMisses(
  points: readonly { readonly x: number; readonly text: string }[],
  { same = EDGE_SAME, near = EDGE_NEAR }: { same?: number; near?: number } = {},
): readonly NearMiss[] {
  const byEdge = new Map<number, string>()
  for (const point of points) {
    const edge = round(point.x)
    if (!byEdge.has(edge)) byEdge.set(edge, point.text)
  }
  const edges = [...byEdge.keys()].sort((a, b) => a - b)
  const misses: NearMiss[] = []
  for (let at = 1; at < edges.length; at += 1) {
    const gap = edges[at] - edges[at - 1]
    if (gap > same && gap <= near) {
      misses.push({
        left: { x: edges[at - 1], text: byEdge.get(edges[at - 1]) ?? "" },
        right: { x: edges[at], text: byEdge.get(edges[at]) ?? "" },
        gap,
      })
    }
  }
  return misses
}

export function columns(
  rows: readonly MeasuredRow[],
): readonly (readonly MeasuredRow[])[] {
  const groups: MeasuredRow[][] = []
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

function columnAlignment(rows: readonly MeasuredRow[]): readonly string[] {
  const say = (what: string) => (miss: NearMiss) =>
    `${what} of ${quoted(miss.left.text)} starts at ${miss.left.x} px and of ${quoted(miss.right.text)} at ${miss.right.x} px: ${miss.gap} px apart, so they read as misaligned rather than as two columns`
  const marked = rows.filter(
    (row): row is MeasuredRow & { readonly mark: Box } => row.mark !== null,
  )
  const centre = ({ mark }: { readonly mark: Box }) => (mark.left + mark.right) / 2
  const at = (x: number) =>
    marked.filter(({ mark }) => Math.abs(round(mark.left) - x) <= EDGE_SAME)
  const oneCentre = ({ left, right }: NearMiss) =>
    at(left.x).every((a) =>
      at(right.x).every((b) => Math.abs(centre(a) - centre(b)) <= EDGE_SAME),
    )
  return [
    ...nearMisses(rows.map((row) => ({ x: row.label.left, text: row.text }))).map(
      say("the text"),
    ),
    ...nearMisses(marked.map((row) => ({ x: row.mark.left, text: row.text })))
      .filter((miss) => !oneCentre(miss))
      .map(say("the leading icon")),
  ]
}

export function alignmentFindings(rows: readonly MeasuredRow[]): readonly string[] {
  return columns(rows).flatMap(columnAlignment)
}

export function markFindings(rows: readonly MeasuredRow[]): readonly string[] {
  return rows
    .filter(
      (row): row is MeasuredRow & { readonly mark: Box } =>
        row.mark !== null && row.label.lines > 1,
    )
    .flatMap((row) => {
      const mark = (row.mark.top + row.mark.bottom) / 2
      const framesBlock =
        row.markIsTile === true &&
        row.mark.top <= (row.label.top + row.label.bottom) / 2 &&
        row.mark.bottom >= row.label.blockBottom - (row.label.bottom - row.label.top) / 2
      if (framesBlock) {
        const block = (row.label.top + row.label.blockBottom) / 2
        const off = round(Math.abs(mark - block))
        return off > LINE_SLACK
          ? [
              `${quoted(row.text)} has ${row.label.lines} lines and its leading tile frames them but sits ${off} px off their middle: centre the tile on the text block`,
            ]
          : []
      }
      const line = (row.label.top + row.label.bottom) / 2
      const off = round(Math.abs(mark - line))
      return off > LINE_SLACK
        ? [
            `${quoted(row.text)} has ${row.label.lines} lines and its leading icon sits ${off} px off its first line: put the icon on the first line, as every one-line row has it, or make it a tile that frames every line`,
          ]
        : []
    })
}

export function actionFindings(
  rows: readonly MeasuredRow[],
  when = "at rest",
): readonly string[] {
  const groups = new Map<string, { count: number; texts: string[] }>()
  for (const row of rows) {
    if (row.actions.length < 2) continue
    if (row.paired && row.actions.length === 2) continue
    if (row.inDialog && row.actions.length <= 2 && row.actions.every((each) => each.icon))
      continue
    const names = row.actions.map((action) => action.name).join(", ")
    const group = groups.get(names) ?? { count: row.actions.length, texts: [] }
    group.texts.push(row.text)
    groups.set(names, group)
  }
  return [...groups].map(
    ([names, { count, texts }]) =>
      `${texts.length} ${texts.length === 1 ? "row shows" : "rows show"} ${count} actions ${when} (${names}; ${texts.slice(0, 3).map(quoted).join(", ")}${texts.length > 3 ? ", …" : ""}): a row shows at most one, its ⋯ menu, and the rest go inside it`,
  )
}

export function crumbFindings(
  crumbs: readonly MeasuredCrumb[],
  { same = EDGE_SAME, near = EDGE_NEAR }: { same?: number; near?: number } = {},
): readonly string[] {
  return crumbs.flatMap((crumb) => {
    const x = round(crumb.x)
    const column = round(crumb.column)
    const gap = Math.abs(x - column)
    return gap > same && gap <= near
      ? [
          `the breadcrumb's first step ${quoted(crumb.text)} starts at ${x} px and the page's column at ${column} px: ${gap} px apart, so the trail reads as misaligned with the page it heads`,
        ]
      : []
  })
}

export function codeFindings(lines: readonly string[]): readonly string[] {
  return lines.map(
    (line) =>
      `the code block that starts ${quoted(line)} draws a second background behind its text: a block of code is one panel, and only code inside a sentence is a chip`,
  )
}

export function screenFindings({
  rest,
  hovered = [],
  tiles = [],
  crumbs = [],
  code = [],
}: {
  readonly rest: readonly MeasuredRow[]
  readonly hovered?: readonly MeasuredRow[]
  readonly tiles?: readonly MeasuredRow[]
  readonly crumbs?: readonly MeasuredCrumb[]
  readonly code?: readonly string[]
}): readonly string[] {
  return [
    ...new Set([
      ...crumbFindings(crumbs),
      ...codeFindings(code),
      ...alignmentFindings(rest),
      ...markFindings(rest),
      ...markFindings(tiles),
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

export function screensFor(
  changed: readonly string[],
  screens: readonly CoherenceScreen[],
  isUiSource: (path: string) => boolean,
): { readonly screens: readonly CoherenceScreen[]; readonly unshown: readonly string[] } {
  const ui = changed.filter(isUiSource)
  const owns = (screen: CoherenceScreen, path: string) =>
    (screen.sources ?? []).some((source) => path.startsWith(source))
  return {
    screens: screens.filter((screen) => ui.some((path) => owns(screen, path))),
    unshown: ui.filter((path) => !screens.some((screen) => owns(screen, path))),
  }
}

export function collectRows({
  scope = null,
  kept = false,
}: { readonly scope?: string | null; readonly kept?: boolean } = {}): MeasuredRow[] {
  const ROW =
    "[role=listitem], [role=option], [role=treeitem], [role=row], li, [data-row]"
  const CONTROL = "button, a[href], [role=button], input, select, textarea"
  const root = scope ? document.querySelector(scope) : document.body
  if (!root) return []
  const shown = (element: Element, until: Element): boolean => {
    for (
      let at: Element | null = element;
      at && at !== until.parentElement;
      at = at.parentElement
    ) {
      const style = getComputedStyle(at)
      if (style.visibility === "hidden" || style.display === "none") return false
      if (Number(style.opacity) < 0.05) return false
    }
    const rect = element.getBoundingClientRect()
    return rect.width >= 4 && rect.height >= 4
  }
  const disclosure = (control: Element): boolean =>
    control.hasAttribute("aria-expanded") && !control.hasAttribute("aria-haspopup")
  const box = (rect: DOMRect): Box => ({
    left: +rect.left.toFixed(1),
    top: +rect.top.toFixed(1),
    right: +rect.right.toFixed(1),
    bottom: +rect.bottom.toFixed(1),
  })
  const viewport = { width: innerWidth, height: innerHeight }
  const rowLike = (element: Element): boolean => {
    const rect = element.getBoundingClientRect()
    return rect.height >= 20 && rect.height <= 96 && rect.width >= rect.height * 3
  }
  const repeated = new Set<Element>()
  for (const parent of Array.from(root.querySelectorAll("*"))) {
    const kinds = new Map<string, Element[]>()
    for (const child of Array.from(parent.children)) {
      if (!child.className || typeof child.className !== "string") continue
      const kind = `${child.tagName}.${child.className}`
      const bucket = kinds.get(kind) ?? []
      bucket.push(child)
      kinds.set(kind, bucket)
    }
    for (const same of kinds.values()) {
      if (same.length >= 2 && same.every(rowLike)) {
        for (const child of same) repeated.add(child)
      }
    }
  }
  const on = (row: Element, rect: DOMRect): boolean => {
    const x = Math.min(Math.max(rect.left + 12, 0), viewport.width - 1)
    const y = Math.min(Math.max((rect.top + rect.bottom) / 2, 0), viewport.height - 1)
    const hit = document.elementFromPoint(x, y)
    return Boolean(hit && (row.contains(hit) || hit.contains(row)))
  }
  const ROLE_ROW = "[role=listitem], [role=option], [role=treeitem], [role=row]"
  const found = kept
    ? []
    : [...new Set([...Array.from(root.querySelectorAll(ROW)), ...repeated])].filter(
        (row) => {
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
        },
      )
  if (!kept) {
    for (const old of Array.from(document.querySelectorAll("[data-coherence-row]")))
      old.removeAttribute("data-coherence-row")
    found.forEach((row, index) => row.setAttribute("data-coherence-row", String(index)))
  }
  const rows = Array.from(document.querySelectorAll("[data-coherence-row]")).sort(
    (a, b) =>
      Number((a as HTMLElement).dataset.coherenceRow) -
      Number((b as HTMLElement).dataset.coherenceRow),
  )
  const rowSet = new Set(rows)
  const rowOf = (element: Element | null): Element | null => {
    for (let at = element; at; at = at.parentElement) if (rowSet.has(at)) return at
    return null
  }
  const own = (row: Element, element: Element): boolean => rowOf(element) === row
  return rows.flatMap((row): MeasuredRow[] => {
    const index = Number((row as HTMLElement).dataset.coherenceRow)
    const width = row.getBoundingClientRect().width
    const controls = [
      ...new Set(
        Array.from(row.querySelectorAll(CONTROL))
          .filter((control) => own(row, control) && shown(control, row))
          .map((control) => {
            const whole = control.closest(
              '[data-slot="segmented-control"], [data-slot="stepper"], [data-slot="model-level-picker-level"]',
            )
            return whole && own(row, whole) ? whole : control
          }),
      ),
    ]
    const main = (control: Element) =>
      control.getBoundingClientRect().width >= width * 0.5
    const dismiss = (control: Element) =>
      control.matches(".desktop-notice [data-notice-dismiss]")
    const field = (control: Element) =>
      control.matches(
        'input[type="text"], input[type="number"], input:not([type]), textarea',
      )
    const actions = controls.filter(
      (control) =>
        !main(control) && !disclosure(control) && !dismiss(control) && !field(control),
    )
    const skipped = (node: Node) =>
      actions.some((control) => control.contains(node)) ||
      controls.some((control) => disclosure(control) && control.contains(node))
    const markish = Array.from(row.querySelectorAll("*")).find((element) => {
      const rect = element.getBoundingClientRect()
      if (rect.width > 40 || rect.height > 40 || rect.width < 8 || rect.height < 8)
        return false
      if (!own(row, element) || skipped(element) || !shown(element, row)) return false
      if (element.matches("svg, img, canvas, [role=img], [data-slot=avatar]")) return true
      const text = (element.textContent ?? "").trim()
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
    const withDrawnStart = (node: Node, rect: DOMRect): DOMRect => {
      for (let at = node.parentElement; at; at = at === row ? null : at.parentElement) {
        const before = document.createRange()
        before.setStart(at, 0)
        before.setEnd(node, 0)
        if ([...before.getClientRects()].some(({ width }) => width > 0)) return rect
        const { content, position, display, font } = getComputedStyle(at, "::before")
        if (/^".*\S.*"$/.test(content) && position === "static" && display === "inline") {
          const pen = document.createElement("canvas").getContext("2d")
          if (!pen) return rect
          pen.font = font
          const start = rect.left - pen.measureText(JSON.parse(content)).width
          return new DOMRect(start, rect.top, rect.right - start, rect.height)
        }
      }
      return rect
    }
    const walker = document.createTreeWalker(row, NodeFilter.SHOW_TEXT)
    const texts: { readonly node: Node; readonly rects: readonly DOMRect[] }[] = []
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const parent = node.parentElement
      if (!parent || !own(row, parent) || skipped(parent) || parent.closest("pre"))
        continue
      if (markish && markish.contains(parent)) continue
      if ((node.textContent ?? "").trim().length < 2 || !shown(parent, row)) continue
      const range = document.createRange()
      range.selectNodeContents(node)
      const isClipped = getComputedStyle(parent).overflowY !== "visible"
      const floor = isClipped ? parent.getBoundingClientRect().bottom : Infinity
      const rects = Array.from(range.getClientRects()).filter(
        (rect) => rect.width > 0 && rect.top < floor - 1,
      )
      if (rects.length) texts.push({ node, rects })
    }
    if (!texts.length) return []
    const first = texts[0]
    const label = withDrawnStart(first.node, first.rects[0])
    const column = [label, ...texts.flatMap((text) => text.rects)].filter(
      (rect) => Math.abs(rect.left - label.left) <= 2,
    )
    const tops = new Set(column.map((rect) => Math.round(rect.top)))
    const framed = (element: Element): Element => {
      for (
        let at = element.parentElement;
        at && at !== row && own(row, at);
        at = at.parentElement
      ) {
        const rect = at.getBoundingClientRect()
        if (rect.width > 48 || rect.height > 48) return element
        const style = getComputedStyle(at)
        if (
          (at.textContent ?? "").trim() === "" &&
          (style.borderTopWidth !== "0px" ||
            style.backgroundColor !== "rgba(0, 0, 0, 0)" ||
            style.backgroundImage !== "none")
        )
          return at
      }
      return element
    }
    const tile = markish ? framed(markish) : undefined
    const mark = tile?.getBoundingClientRect()
    return [
      {
        key: index,
        box: box(row.getBoundingClientRect()),
        text: (first.node.textContent ?? "").trim().slice(0, 40),
        label: {
          ...box(label),
          lines: tops.size,
          blockBottom: Math.max(...column.map((rect) => rect.bottom)),
        },
        mark: mark && mark.right <= label.left + 1 ? box(mark) : null,
        markIsTile:
          tile !== undefined &&
          (tile !== markish ||
            (!markish.matches(
              "svg:not([data-file-kind], [data-tile]), img, canvas, [role=img], [data-slot=avatar]",
            ) &&
              mark !== undefined &&
              mark.width >= 24)),
        inDialog: row.closest("[role=dialog]") !== null,
        paired: row.querySelector("[data-paired-actions]") !== null,
        actions: actions.map((control) => ({
          icon: (control.textContent ?? "").trim() === "",
          name: (
            (control.textContent ?? "").trim() ||
            control.getAttribute("aria-label") ||
            ""
          )
            .trim()
            .slice(0, 30),
        })),
      },
    ]
  })
}

export function collectTiles({
  scope = null,
}: { readonly scope?: string | null } = {}): MeasuredRow[] {
  const root = scope ? document.querySelector(scope) : document.body
  if (!root) return []
  const shown = (element: Element): boolean => {
    for (let at: Element | null = element; at; at = at.parentElement) {
      const style = getComputedStyle(at)
      if (style.visibility === "hidden" || style.display === "none") return false
      if (Number(style.opacity) < 0.05) return false
    }
    return true
  }
  const box = (rect: DOMRect) => ({
    left: +rect.left.toFixed(1),
    top: +rect.top.toFixed(1),
    right: +rect.right.toFixed(1),
    bottom: +rect.bottom.toFixed(1),
  })
  const framedTile = (element: Element): boolean => {
    const rect = element.getBoundingClientRect()
    if (rect.width < 24 || rect.width > 48 || Math.abs(rect.width - rect.height) > 4)
      return false
    if ((element.textContent ?? "").trim().length > 2) return false
    const style = getComputedStyle(element)
    return (
      style.borderTopWidth !== "0px" ||
      style.backgroundColor !== "rgba(0, 0, 0, 0)" ||
      style.backgroundImage !== "none"
    )
  }
  const found: MeasuredRow[] = []
  for (const tile of Array.from(root.querySelectorAll("*"))) {
    const text = tile.nextElementSibling
    if (!text || tile.closest("[data-coherence-row]")) continue
    if (!framedTile(tile) || !shown(tile)) continue
    const mark = tile.getBoundingClientRect()
    const rects: DOMRect[] = []
    let title = ""
    const walker = document.createTreeWalker(text, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const parent = node.parentElement
      if (!parent || parent.closest("button, a[href], [role=button], pre")) continue
      if ((node.textContent ?? "").trim().length < 2 || !shown(parent)) continue
      const range = document.createRange()
      range.selectNodeContents(node)
      rects.push(...Array.from(range.getClientRects()).filter((rect) => rect.width > 0))
      title ||= (node.textContent ?? "").trim()
    }
    const label = rects[0]
    if (!label || label.left < mark.right - 1) continue
    const column = rects.filter((rect) => Math.abs(rect.left - label.left) <= 2)
    const container = tile.parentElement?.getBoundingClientRect() ?? mark
    found.push({
      key: found.length,
      box: box(container),
      text: title.slice(0, 40),
      label: {
        ...box(label),
        lines: new Set(column.map((rect) => Math.round(rect.top))).size,
        blockBottom: Math.max(...column.map((rect) => rect.bottom)),
      },
      mark: box(mark),
      markIsTile: true,
      actions: [],
      inDialog: tile.closest("[role=dialog]") !== null,
    })
  }
  return found
}

export function collectCrumbs({
  scope = null,
}: { readonly scope?: string | null } = {}): MeasuredCrumb[] {
  const root = scope ? document.querySelector(scope) : document.body
  if (!root) return []
  const shown = (element: Element): boolean => {
    for (let at: Element | null = element; at; at = at.parentElement) {
      const style = getComputedStyle(at)
      if (style.visibility === "hidden" || style.display === "none") return false
      if (Number(style.opacity) < 0.05) return false
    }
    const rect = element.getBoundingClientRect()
    return rect.width >= 4 && rect.height >= 4
  }
  const trails = Array.from(
    root.querySelectorAll('nav[aria-label], [data-slot="breadcrumb"]'),
  ).filter(
    (nav) =>
      nav.querySelector(
        '[data-slot="breadcrumb-link"], [data-slot="breadcrumb-step"], [data-slot="breadcrumb-current"]',
      ) !== null && shown(nav),
  )
  return trails.flatMap((nav): MeasuredCrumb[] => {
    for (let prev = nav.previousElementSibling; prev; prev = prev.previousElementSibling)
      if (shown(prev)) return []
    const following: Element[] = []
    for (let next = nav.nextElementSibling; next; next = next.nextElementSibling)
      if (shown(next)) following.push(next)
    if (!following.length) return []
    const walker = document.createTreeWalker(nav, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const parent = node.parentElement
      if (!parent || (node.textContent ?? "").trim() === "" || !shown(parent)) continue
      const range = document.createRange()
      range.selectNodeContents(node)
      const rect = Array.from(range.getClientRects()).find((each) => each.width > 0)
      if (!rect) continue
      return [
        {
          text: (node.textContent ?? "").trim().slice(0, 40),
          x: +rect.left.toFixed(1),
          column: +Math.min(
            ...following.map((each) => each.getBoundingClientRect().left),
          ).toFixed(1),
        },
      ]
    }
    return []
  })
}

export function collectFilledCode(): string[] {
  return Array.from(document.querySelectorAll("pre > code"))
    .filter((code) => getComputedStyle(code).backgroundColor !== "rgba(0, 0, 0, 0)")
    .map((code) => (code.textContent ?? "").trim().slice(0, 40))
}
