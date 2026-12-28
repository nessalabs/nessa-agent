export type SheetPanel = {
  height(): number
  width(): number
  expanded(): boolean
  heldBySheet(): boolean
  animate(from: number, to: number): { cancel(): void } | null
}

export function sheetGrowth(panel: SheetPanel) {
  let settled = panel.height()
  let width = panel.width()
  let running: { cancel(): void } | null = null

  return {
    contentChanged() {
      const from = running ? panel.height() : settled
      running?.cancel()
      running = null
      const to = panel.height()
      settled = to
      const nextWidth = panel.width()
      const resized = Math.abs(nextWidth - width) >= 1
      width = nextWidth
      if (resized || panel.expanded() || panel.heldBySheet()) return
      if (from === 0 || Math.abs(to - from) < 1) return
      running = panel.animate(from, to)
    },
    panelChanged() {
      if (running) return
      settled = panel.height()
      width = panel.width()
    },
    finished() {
      running = null
      settled = panel.height()
    },
  }
}

export function durationMilliseconds(value: string) {
  const trimmed = value.trim()
  const parsed = Number.parseFloat(trimmed)
  if (!Number.isFinite(parsed) || parsed < 0) return 0
  return trimmed.endsWith("ms") ? parsed : parsed * 1000
}

export function watchSheetGrowth(content: HTMLElement, panel: HTMLElement) {
  let ours: Animation | null = null
  const style = () => getComputedStyle(panel)
  const growth = sheetGrowth({
    height: () => panel.getBoundingClientRect().height,
    width: () => panel.getBoundingClientRect().width,
    expanded: () => panel.dataset.expanded === "true",
    heldBySheet: () =>
      panel.style.height !== "" ||
      panel.getAnimations().some((animation) => animation !== ours),
    animate(from, to) {
      const duration = durationMilliseconds(
        style().getPropertyValue("--nessa-motion-duration-normal"),
      )
      if (duration === 0) return null
      const animation = panel.animate([{ height: `${from}px` }, { height: `${to}px` }], {
        duration,
        easing:
          style().getPropertyValue("--nessa-motion-easing-standard").trim() || "ease",
      })
      ours = animation
      animation.addEventListener("finish", () => {
        if (ours !== animation) return
        ours = null
        growth.finished()
      })
      return {
        cancel() {
          if (ours === animation) ours = null
          animation.cancel()
        },
      }
    },
  })
  const observer = new ResizeObserver((entries) => {
    if (entries.some((entry) => entry.target === content)) growth.contentChanged()
    else growth.panelChanged()
  })
  observer.observe(content)
  observer.observe(panel)
  return () => {
    observer.disconnect()
    ours?.cancel()
  }
}
