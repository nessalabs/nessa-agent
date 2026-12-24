;(() => {
  let heard = null
  window.addEventListener(
    "wheel",
    (event) => {
      if (event.isTrusted) heard = { event, path: event.composedPath(), at: performance.now() }
    },
    { capture: true, passive: true },
  )
  const slack = 60
  const roomIn = (box, style, back) => {
    const hidden = box.scrollWidth - box.clientWidth
    const left = style.direction === "rtl" ? hidden + box.scrollLeft : box.scrollLeft
    return back ? left > 1 : left < hidden - 1
  }
  const boxTakes = (box, back) => {
    if (box.scrollWidth <= box.clientWidth + 1) return false
    const style = getComputedStyle(box)
    if (style.overflowX !== "auto" && style.overflowX !== "scroll") return false
    return roomIn(box, style, back) || style.overscrollBehaviorX !== "auto"
  }
  const pageTakes = (back) => {
    const styles = [document.documentElement, document.body]
      .filter(Boolean)
      .map((each) => getComputedStyle(each))
    if (styles.some((style) => style.overscrollBehaviorX !== "auto")) return true
    const root = document.scrollingElement
    if (!root || styles.some((style) => /^(hidden|clip)$/.test(style.overflowX))) return false
    return roomIn(root, styles[0], back)
  }
  globalThis.nessaSwipe = (back, since) => {
    if (!heard || performance.now() - heard.at > since + slack) return "unheard"
    if (heard.event.defaultPrevented) return "taken"
    const boxes = heard.path.filter(
      (each) =>
        each instanceof Element &&
        each !== document.documentElement &&
        each !== document.body,
    )
    return boxes.some((box) => boxTakes(box, back)) || pageTakes(back) ? "taken" : "free"
  }
})()
