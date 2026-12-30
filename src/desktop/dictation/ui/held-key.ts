export function ignoreUntilReleased(key: string, view: Window): void {
  const stop = () => {
    view.removeEventListener("keydown", again, true)
    view.removeEventListener("keyup", released, true)
    view.removeEventListener("blur", stop)
  }
  const again = (event: KeyboardEvent) => {
    if (event.key !== key) return
    if (!event.repeat) return stop()
    event.preventDefault()
    event.stopImmediatePropagation()
  }
  const released = (event: KeyboardEvent) => {
    if (event.key === key) stop()
  }
  view.addEventListener("keydown", again, true)
  view.addEventListener("keyup", released, true)
  view.addEventListener("blur", stop)
}
