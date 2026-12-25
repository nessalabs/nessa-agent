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
  const pageBox = () => {
    const own = getComputedStyle(document.documentElement)
    return own.overflowX === "visible" && document.body
      ? { style: getComputedStyle(document.body), body: true }
      : { style: own, body: false }
  }
  const pageTakes = (back, { style }) => {
    const root = document.documentElement
    const says = [root, document.body].filter(Boolean).map((each) => getComputedStyle(each))
    if (says.some((each) => each.overscrollBehaviorX !== "auto")) return true
    if (style.overflowX === "hidden" || style.overflowX === "clip") return false
    return roomIn(document.scrollingElement ?? root, says[0], back)
  }
  globalThis.nessaSwipe = (back, since) => {
    if (!heard || performance.now() - heard.at > since + slack) return "unheard"
    if (heard.event.defaultPrevented) return "taken"
    const page = pageBox()
    const boxes = heard.path.filter(
      (each) =>
        each instanceof Element &&
        each !== document.documentElement &&
        !(page.body && each === document.body),
    )
    return boxes.some((box) => boxTakes(box, back)) || pageTakes(back, page)
      ? "taken"
      : "free"
  }
})()
