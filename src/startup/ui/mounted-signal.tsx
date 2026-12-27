import { useLayoutEffect } from "react"

export function StartupMounted() {
  useLayoutEffect(() => {
    document.documentElement.dataset.nessaMounted = "1"
  }, [])
  return null
}
