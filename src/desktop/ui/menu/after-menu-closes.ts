import { useRef } from "react"

export function useAfterMenuCloses() {
  const chosen = useRef<(() => void) | null>(null)
  const take = () => {
    const action = chosen.current
    chosen.current = null
    return action
  }
  return {
    choose: (action: () => void) => () => {
      chosen.current = action
    },
    onOpenChange: (open: boolean) => {
      if (open) take()?.()
    },
    onCloseAutoFocus: (event: Event) => {
      const action = take()
      if (!action) return
      event.preventDefault()
      action()
    },
  }
}
