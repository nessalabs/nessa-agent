const lineHeight = 16

export function scrollAs(scroller: HTMLElement | null, wheel: WheelEvent) {
  if (!scroller || wheel.ctrlKey) return
  scroller.dispatchEvent(new WheelEvent("wheel", { ...options(wheel), bubbles: false }))
  const step =
    wheel.deltaMode === WheelEvent.DOM_DELTA_LINE
      ? lineHeight
      : wheel.deltaMode === WheelEvent.DOM_DELTA_PAGE
        ? scroller.clientHeight
        : 1
  scroller.scrollTop += wheel.deltaY * step
}

const options = ({ deltaX, deltaY, deltaMode }: WheelEvent): WheelEventInit => ({
  deltaX,
  deltaY,
  deltaMode,
  cancelable: true,
})
