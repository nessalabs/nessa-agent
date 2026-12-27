export function contextMenuFromKey(event: {
  key: string
  shiftKey: boolean
  target: EventTarget
  preventDefault(): void
}): boolean {
  if (event.key !== "ContextMenu" && !(event.shiftKey && event.key === "F10"))
    return false
  if (!(event.target instanceof HTMLElement)) return false
  event.preventDefault()
  const box = event.target.getBoundingClientRect()
  event.target.dispatchEvent(
    new MouseEvent("contextmenu", {
      bubbles: true,
      cancelable: true,
      clientX: box.left + 16,
      clientY: box.top + box.height / 2,
    }),
  )
  return true
}
