export function settleOnReshape(home: HTMLElement): () => void {
  if (typeof ResizeObserver === "undefined") return () => {}
  const shape = () => getComputedStyle(home).getPropertyValue("--workspace-home-settle")
  let seen: string | undefined
  const observer = new ResizeObserver(() => {
    const next = shape()
    if (next === seen) return
    const hadShape = seen !== undefined
    seen = next
    if (hadShape) home.dataset.reshaped = ""
  })
  observer.observe(home)
  return () => observer.disconnect()
}
