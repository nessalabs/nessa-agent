import * as React from "react"

const darkQuery = "(prefers-color-scheme: dark)"

function subscribe(callback: () => void) {
  const query = window.matchMedia(darkQuery)
  query.addEventListener("change", callback)
  return () => query.removeEventListener("change", callback)
}

export function useColorScheme(): "light" | "dark" {
  const isDark = React.useSyncExternalStore(
    subscribe,
    () => window.matchMedia(darkQuery).matches,
    () => false,
  )

  React.useLayoutEffect(() => {
    document.documentElement.classList.toggle("dark", isDark)
  }, [isDark])

  return isDark ? "dark" : "light"
}
