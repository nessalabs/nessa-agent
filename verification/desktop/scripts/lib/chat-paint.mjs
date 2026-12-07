export async function clockOffset(page) {
  let best
  for (let i = 0; i < 5; i++) {
    const start = performance.now()
    const sampled = await page.evaluate(() => performance.now())
    const end = performance.now()
    const uncertaintyMs = (end - start) / 2
    if (!best || uncertaintyMs < best.uncertaintyMs)
      best = { offsetMs: start + uncertaintyMs - sampled, uncertaintyMs }
  }
  return best
}

export function armPaint({ marker, selector, slot = "user" }) {
  const samples = (window.__chatPaintSlots ??= Object.create(null))
  const sample = (samples[slot] = { action: null, paint: null })
  if (slot === "user") window.__chatSample = sample
  function markerIsVisible(row, start) {
    const end = start + marker.length
    const walker = document.createTreeWalker(row, NodeFilter.SHOW_TEXT)
    let offset = 0
    for (let node; (node = walker.nextNode());) {
      const next = offset + node.length
      if (next > start && node.length) {
        const range = document.createRange()
        range.setStart(node, Math.max(0, start - offset))
        range.setEnd(node, Math.min(node.length, end - offset))
        const parent = node.parentElement
        if (!parent.checkVisibility({ opacityProperty: true, visibilityProperty: true }))
          return false
        const rects = [...range.getClientRects()]
        const visible =
          rects.length > 0 &&
          rects.every((rect) => {
            const left = Math.max(0, rect.left)
            const right = Math.min(innerWidth, rect.right)
            const top = Math.max(0, rect.top)
            const bottom = Math.min(innerHeight, rect.bottom)
            if (left >= right || top >= bottom) return false
            return (
              document.elementFromPoint((left + right) / 2, (top + bottom) / 2) === parent
            )
          })
        if (!visible) return false
        if (next >= end) return true
      }
      offset = next
    }
    return false
  }
  function observe(visibleBefore) {
    if (samples[slot] !== sample) return
    let visible = false
    if (document.visibilityState === "visible") {
      for (const row of document.querySelectorAll(selector)) {
        const text = row.textContent
        let start = text.indexOf(marker)
        while (start !== -1) {
          if (markerIsVisible(row, start)) {
            visible = true
            break
          }
          start = text.indexOf(marker, start + marker.length)
        }
        if (visible) break
      }
    }
    if (visible && visibleBefore) sample.paint = performance.now()
    else requestAnimationFrame(() => observe(visible))
  }
  requestAnimationFrame(() => observe(false))
}

export function summarize(samples, ceiling) {
  const values = samples.map((s) => s.peerPaintMs ?? Infinity).sort((a, b) => a - b)
  function percentile(p) {
    const value = values[Math.ceil(values.length * p) - 1]
    return Number.isFinite(value) ? value : null
  }
  return {
    samples: samples.length,
    missesAt5s: values.filter((x) => !Number.isFinite(x)).length,
    withinTarget: values.filter((x) => x <= ceiling).length,
    targetMs: ceiling,
    p50: percentile(0.5),
    p95: percentile(0.95),
    p99: percentile(0.99),
  }
}
