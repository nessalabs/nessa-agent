export const SLOW_4G = {
  latency: 562.5,
  downloadThroughput: (1.6 * 1024 * 1024 * 0.9) / 8,
  uploadThroughput: (750 * 1024 * 0.9) / 8,
}

export const INPUT_PARDON_MS = 500

const SESSION_GAP_MS = 1000
const SESSION_WINDOW_MS = 5000

export function sessionScore(shifts) {
  const ordered = shifts.filter((shift) => !shift.expected).sort((a, b) => a.t - b.t)
  let best = 0
  let sum = 0
  let start = -Infinity
  let last = -Infinity
  for (const shift of ordered) {
    if (shift.t - last > SESSION_GAP_MS || shift.t - start > SESSION_WINDOW_MS) {
      sum = 0
      start = shift.t
    }
    sum += shift.value
    last = shift.t
    if (sum > best) best = sum
  }
  return Number(best.toFixed(4))
}

export function isExpected(shift, steps) {
  const covering = steps.filter(
    (candidate) => shift.t >= candidate.at && shift.t <= candidate.until,
  )
  return covering.some((step) => {
    if (!step.region) return false
    if (!step.streaming && shift.t - step.at > INPUT_PARDON_MS) return false
    if (!shift.sources || shift.sources.length === 0) return false
    return shift.sources.every(
      (source) => source.inRegion && source.region === step.region,
    )
  })
}

export function classifyRun(engine, layoutShifts, sampledShifts, steps) {
  const layout = markExpected(layoutShifts, steps)
  const sampled = markExpected(sampledShifts, steps)
  return {
    scored: engine === "chromium" ? layout : sampled,
    sampled,
  }
}

export function markExpected(shifts, steps) {
  return shifts.map((shift) => ({ ...shift, expected: isExpected(shift, steps) }))
}

export function approxShiftValue(from, to, viewport) {
  const width = viewport.w
  const height = viewport.h
  const viewArea = width * height
  if (!(viewArea > 0) || !from || !to) return 0
  const impact = Math.min(viewArea, Math.max(0, from.w) * Math.max(0, from.h)) / viewArea
  const distance =
    Math.max(Math.abs(to.x - from.x), Math.abs(to.y - from.y)) / Math.max(width, height)
  return impact * Math.min(1, distance)
}

const MOVE_WITH_SHIFT_MS = 100

export function interactiveMoves(shifts, limit) {
  const hits = []
  for (const shift of shifts) {
    if (shift.expected) continue
    for (const source of shift.sources ?? []) {
      if (!source.interactive || !source.from || !source.to) continue
      const dx = Math.abs(source.to.x - source.from.x)
      const dy = Math.abs(source.to.y - source.from.y)
      if (dx >= limit || dy >= limit) hits.push({ t: shift.t, node: source.node, dx, dy })
    }
  }
  return hits
}

export function controlMoves(engine, sampled, layout, limit) {
  const hits = interactiveMoves(sampled, limit)
  if (engine !== "chromium") return hits
  const anchors = (layout ?? []).filter((shift) => !shift.expected)
  return hits.filter((hit) =>
    anchors.some((shift) => Math.abs(shift.t - hit.t) <= MOVE_WITH_SHIFT_MS),
  )
}

export function msUntilLengthChange(text, cap = 50_000) {
  const minute = /^(\d+)m (\d+)s$/.exec(text)
  const second = /^(\d+)s$/.exec(text)
  const seconds = minute ? Number(minute[2]) : second ? Number(second[1]) : null
  if (seconds === null || !Number.isFinite(seconds)) return cap
  const boundary = seconds < 9 ? 9 - seconds : seconds === 9 ? 0 : 59 - seconds
  return Math.min(cap, boundary * 1000 + 1500)
}

export function keepSampledMove(recorded, dx, dy, limit) {
  if (recorded < 400) return true
  return dx >= limit || dy >= limit
}

export function cannotMeasure(engine, truncated, error) {
  return Boolean(error) || (engine === "webkit" && Boolean(truncated))
}

export function pageScript(movePx = 8) {
  const limit = Number(movePx)
  const safe = Number.isFinite(limit) ? limit : 8
  return `window.__shiftMoveLimit = ${safe}\n${rememberRemoval}\n${stampedRegion}\n${keepSampledMove}\n${observeShifts}\nobserveShifts()\n`
}

export function exitStatus(targets, threshold) {
  if (targets.length === 0) return 2
  const failed = targets.some(
    (target) =>
      target.unexpectedCls > threshold || (target.moves && target.moves.length > 0),
  )
  if (failed) return 1
  if (targets.some((target) => target.cannotRun)) return 2
  return 0
}

export function markdownReport(label, targets, threshold, movePx) {
  const lines = [
    `# Layout shifts: ${label}`,
    "",
    `Unexpected session score above ${threshold}, or an interactive element moving ${movePx}px, fails the run.`,
    "A shift inside a step's region is expected and is not part of the score. `hadRecentInput` is not.",
    "",
    "| Page | Width | Engine | Unexpected score | Shifts | Unexpected | Interactive moves |",
    "| --- | --- | --- | --- | --- | --- | --- |",
  ]
  for (const target of targets) {
    const unexpected = target.shifts.filter((shift) => !shift.expected).length
    lines.push(
      `| ${target.name} | ${target.width} | ${target.engine} | ${target.unexpectedCls} | ${target.shifts.length} | ${unexpected} | ${target.moves.length} |`,
    )
  }
  for (const target of targets) {
    lines.push(
      "",
      `## ${target.name} (${target.width}, ${target.engine})`,
      "",
      `Route \`${target.route}\` · video \`${target.video ?? ""}\``,
    )
    if (target.note) lines.push("", target.note)
    if (target.error) lines.push("", `**Error:** ${target.error}`)
    if (target.missed.length) lines.push("", `Not exercised: ${target.missed.join(", ")}`)
    if (target.moves?.length) {
      lines.push("", "Interactive moves:")
      for (const move of target.moves)
        lines.push(`- ${move.t}ms \`${move.node}\` ${move.dx}px, ${move.dy}px`)
    }
    if (!target.shifts.length) {
      lines.push("", "No shifts recorded.")
      continue
    }
    for (const shift of target.shifts) {
      const tags = [
        shift.phase,
        shift.expected && "expected",
        shift.afterInput && "after input",
      ].filter(Boolean)
      lines.push("", `- **${shift.t}ms**, score ${shift.value} (${tags.join(", ")})`)
      for (const source of shift.sources) {
        const move =
          source.from && source.to
            ? `(${source.from.x},${source.from.y} ${source.from.w}×${source.from.h}) → (${source.to.x},${source.to.y} ${source.to.w}×${source.to.h})`
            : ""
        lines.push(`  - \`${source.node}\` ${move}`)
      }
    }
  }
  return lines.join("\n") + "\n"
}

export function rememberRemoval(node, parent, region) {
  if (!region || !node || node.nodeType !== 1) return
  const inside = node.closest(region) || parent?.closest?.(region)
  if (!inside) return
  const mark = (el) => {
    el.setAttribute("data-shift-was-in-region", region)
    for (const child of el.children) mark(child)
  }
  mark(node)
}

export function stampedRegion(el, region) {
  if (region && el?.closest?.(region)) return { inRegion: true, region }
  const marked = el?.getAttribute?.("data-shift-was-in-region") || ""
  if (marked) return { inRegion: true, region: marked }
  return { inRegion: false, region: region || "" }
}

export function observeShifts() {
  const describe = (node) => {
    if (!node) return "(removed)"
    let el = node.nodeType === 1 ? node : node.parentElement
    if (!el) return node.nodeName
    const parts = []
    for (let i = 0; el && i < 4; i += 1, el = el.parentElement) {
      if (el.hasAttribute("data-shift-outline")) break
      let piece = el.tagName.toLowerCase()
      if (el.id) piece += "#" + el.id
      const classes = [...el.classList]
        .filter((name) => name !== "desktop-column-sizer")
        .slice(0, 2)
      if (classes.length) piece += classes.map((name) => "." + CSS.escape(name)).join("")
      const testId = el.getAttribute("data-testid")
      if (testId) piece += `[data-testid=${JSON.stringify(testId)}]`
      const session = el.getAttribute("data-session-row")
      if (session) piece += `[data-session-row=${JSON.stringify(session)}]`
      parts.unshift(piece)
      if (el === document.body) break
    }
    return parts.join(" > ")
  }
  const rect = (box) =>
    box && {
      x: Math.round(box.x),
      y: Math.round(box.y),
      w: Math.round(box.width),
      h: Math.round(box.height),
    }
  const interactive = (el) =>
    !!(
      el &&
      el.closest(
        "a,button,input,select,textarea,[role=button],[role=tab],[role=link],[role=menuitem]",
      )
    )
  const watch = () => window.__shiftWatch || { region: "", streaming: false, at: 0 }
  const stamp = (el) => stampedRegion(el, watch().region)
  const flash = (box) => {
    if (!box || !document.documentElement) return
    const outline = document.createElement("div")
    outline.setAttribute("data-shift-outline", "")
    outline.style.cssText =
      `position:fixed;left:${box.x}px;top:${box.y}px;width:${box.width}px;height:${box.height}px;` +
      "outline:3px solid #ff2d2d;background:rgba(255,45,45,.15);pointer-events:none;z-index:2147483647;"
    document.documentElement.appendChild(outline)
    setTimeout(() => outline.remove(), 600)
  }
  window.__shifts = []
  window.__boxes = []
  window.__shiftPhase = "load"
  window.__shiftWatch = { region: "", streaming: false, at: 0 }
  new MutationObserver((records) => {
    const region = watch().region
    if (!region) return
    for (const record of records)
      for (const node of record.removedNodes) rememberRemoval(node, record.target, region)
  }).observe(document, { childList: true, subtree: true })
  if (
    typeof PerformanceObserver === "function" &&
    PerformanceObserver.supportedEntryTypes?.includes("layout-shift")
  ) {
    new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) {
        window.__shifts.push({
          t: Math.round(entry.startTime),
          phase: window.__shiftPhase,
          value: Number(entry.value.toFixed(4)),
          afterInput: entry.hadRecentInput,
          sources: (entry.sources || [])
            .map((source) => {
              const el =
                source.node &&
                (source.node.nodeType === 1 ? source.node : source.node.parentElement)
              if (el && el.closest("[data-shift-outline]")) return null
              flash(source.currentRect)
              return {
                node: describe(source.node),
                interactive: interactive(el),
                from: rect(source.previousRect),
                to: rect(source.currentRect),
                ...stamp(el),
              }
            })
            .filter(Boolean),
        })
      }
    }).observe({ type: "layout-shift", buffered: true })
  }
  const seen = new Map()
  let serial = 0
  const layoutBox = (el) => {
    let x = 0
    let y = 0
    let node = el
    const guard = new Set()
    while (node && !guard.has(node)) {
      guard.add(node)
      x += node.offsetLeft
      y += node.offsetTop
      node = node.offsetParent
    }
    return {
      x: Math.round(x),
      y: Math.round(y),
      w: Math.round(el.offsetWidth),
      h: Math.round(el.offsetHeight),
    }
  }
  const sample = () => {
    const nodes = document.querySelectorAll(
      "button, a, input, textarea, select, [role=tab], [role=button], [role=menuitem], time, .workspace-live-time",
    )
    const live = new Set()
    for (const el of nodes) {
      if (el.closest("[data-shift-outline]")) continue
      if (!el.dataset.shiftId) {
        serial += 1
        el.dataset.shiftId = String(serial)
      }
      const id = el.dataset.shiftId
      live.add(id)
      const box = layoutBox(el)
      if (box.w === 0 && box.h === 0) continue
      const previous = seen.get(id)
      seen.set(id, box)
      if (!previous) continue
      if (previous.x === box.x && previous.y === box.y) continue
      const dx = Math.abs(box.x - previous.x)
      const dy = Math.abs(box.y - previous.y)
      const limit = window.__shiftMoveLimit || 8
      if (!keepSampledMove(window.__boxes.length, dx, dy, limit)) {
        window.__boxesTruncated = true
        continue
      }
      window.__boxes.push({
        t: Math.round(performance.now()),
        phase: window.__shiftPhase,
        value: 0,
        afterInput: false,
        sources: [
          {
            node: describe(el),
            interactive: interactive(el),
            from: previous,
            to: box,
            ...stamp(el),
          },
        ],
      })
    }
    for (const id of seen.keys()) if (!live.has(id)) seen.delete(id)
    requestAnimationFrame(sample)
  }
  requestAnimationFrame(sample)
}
