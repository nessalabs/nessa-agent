import * as React from "react"

export function useDropNavigationGuard() {
  React.useEffect(() => {
    const preventNavigation = (event: DragEvent) => event.preventDefault()
    window.addEventListener("dragover", preventNavigation)
    window.addEventListener("drop", preventNavigation)
    return () => {
      window.removeEventListener("dragover", preventNavigation)
      window.removeEventListener("drop", preventNavigation)
    }
  }, [])
}
