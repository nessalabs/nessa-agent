import { useCallback, type RefCallback } from "react"

export function usePaneDrag(
  onPress: (handle: HTMLElement, event: PointerEvent) => void,
): RefCallback<HTMLElement> {
  return useCallback(
    (area: HTMLElement | null) => {
      if (!area) return
      const press = (event: PointerEvent) => {
        const target = event.target as HTMLElement
        const handle = target.closest<HTMLElement>("[data-drag-pane]")
        if (!handle || target.closest("button, input, textarea, a, [role='menuitem']"))
          return
        onPress(handle, event)
      }
      area.addEventListener("pointerdown", press)
      return () => area.removeEventListener("pointerdown", press)
    },
    [onPress],
  )
}
