export interface DismissKeyPress {
  key: string
  repeat: boolean
  metaKey: boolean
  ctrlKey: boolean
  preventDefault(): void
}

export interface DismissKeyTarget {
  addEventListener(type: "keydown", handler: (event: DismissKeyPress) => void): void
  removeEventListener(type: "keydown", handler: (event: DismissKeyPress) => void): void
}

function dismissesSetup(event: DismissKeyPress): boolean {
  if (event.repeat) return false
  return event.key.toLowerCase() === "q" && (event.metaKey || event.ctrlKey)
}

export function listenForDismiss(
  target: DismissKeyTarget,
  active: boolean,
  dismiss: () => void,
): () => void {
  if (!active) return () => undefined
  function onKeyDown(event: DismissKeyPress) {
    if (!dismissesSetup(event)) return
    event.preventDefault()
    dismiss()
  }
  target.addEventListener("keydown", onKeyDown)
  return () => target.removeEventListener("keydown", onKeyDown)
}
