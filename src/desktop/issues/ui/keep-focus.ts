export function keepFocusIn(root: HTMLElement): () => void {
  const before = document.activeElement
  const held = before !== null && before !== document.body
  return () =>
    void requestAnimationFrame(() => {
      const focused = document.activeElement
      if (!held || (focused && focused !== document.body && focused.isConnected)) return
      root.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')?.focus()
    })
}
