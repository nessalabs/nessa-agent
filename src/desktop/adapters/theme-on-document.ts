import { useLayoutEffect } from "react"
import { defaultDesktopTheme } from "../model/theme"

export function useThemeOnDocument(): void {
  useLayoutEffect(() => {
    document.documentElement.dataset.desktopTheme = defaultDesktopTheme
  }, [])
}
