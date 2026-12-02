/**
 * Layout-shift scoring for the manual check. The page records what moved;
 * this module decides which of those records are unexpected, the session
 * score, and the process exit. The rule is docs/design/layout-shift.md.
 */

/** DevTools' Slow 4G preset. Throughput is bytes per second. */
export const SLOW_4G = {
  latency: 562.5,
  downloadThroughput: (1.6 * 1024 * 1024 * 0.9) / 8,
  uploadThroughput: (750 * 1024 * 0.9) / 8,
}

/** How long a click or a key pardons the region it named. The send step does not use this. */
export const INPUT_PARDON_MS = 500

const SESSION_GAP_MS = 1000
const SESSION_WINDOW_MS = 5000

/**
 * Chrome's session window over the shifts that were not expected: the largest
 * sum of scores under a second apart and at most five seconds long.
 */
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

/**
 * A shift is expected only inside the step that was running, and only when
 * every source was inside the region that step named. A click pardons its
 * region for 500 ms. A streaming step pardons its region until it ends.
 * Recent input on its own pardons nothing: `afterInput` is not read.
 */
export function isExpected(shift, steps) {
  const covering = steps.filter(
    (candidate) => shift.t >= candidate.at && shift.t <= candidate.until,
  )
  return covering.some((step) => {
    if (!step.region) return false
    if (!step.streaming && shift.t - step.at > INPUT_PARDON_MS) return false
    if (!shift.sources || shift.sources.length === 0) return false
    return shift.sources.every((source) => {
      if (source.inRegion && source.region === step.region) return true
      // A dismissed overview's rows are already detached, so they cannot
      // stamp the region. Going to an empty box during that leave is the click.
      const gone = source.to && source.to.w === 0 && source.to.h === 0
      return Boolean(step.streaming && gone && step.region.includes(".workspace-content"))
    })
  })
}

export function markExpected(shifts, steps) {
  return shifts.map((shift) => ({ ...shift, expected: isExpected(shift, steps) }))
}

/**
 * Layout Instability's two fractions, for an engine that does not report
 * them. Impact is the moved box over the viewport. Distance is the larger
 * axis of the move over the larger viewport edge. Transforms are not part
 * of the box: callers pass offset positions.
 */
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

/** Unexpected moves of an interactive element by at least `limit` pixels on either axis. */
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

/**
 * How long to wait for `elapsed`'s text to change length: `9s` to `10s`,
 * `59s` to `1m 0s`, `1m 9s` to `1m 10s`. The extra 1.5 s covers the tick.
 * Unknown text waits the cap, so a label the parser does not know is still watched.
 */
export function msUntilLengthChange(text, cap = 50_000) {
  const minute = /^(\d+)m (\d+)s$/.exec(text)
  const second = /^(\d+)s$/.exec(text)
  const seconds = minute ? Number(minute[2]) : second ? Number(second[1]) : null
  if (seconds === null || !Number.isFinite(seconds)) return cap
  const boundary = seconds < 9 ? 9 - seconds : seconds === 9 ? 0 : 59 - seconds
  return Math.min(cap, boundary * 1000 + 1500)
}

/** 1 when the threshold or the move limit broke, 2 when a page could not be measured, else 0. */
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

/**
 * Installed before navigation. Records Layout Instability entries and, for
 * an engine without that API, layout-box moves. Selectors only: the report
 * is read by an agent, and the page renders anyone's text.
 */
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
  const stamp = (el) => {
    const current = watch()
    const inRegion = !!(current.region && el && el.closest(current.region))
    return { inRegion, region: current.region || "" }
  }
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
  if (typeof PerformanceObserver === "function") {
    try {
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
    } catch {
      // The engine has no layout-shift entry. The box sampler below is the record.
    }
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
      if (window.__boxes.length >= 400) continue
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
