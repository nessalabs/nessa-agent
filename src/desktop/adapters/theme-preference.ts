import { useLayoutEffect } from "react"
import { parseDesktopTheme } from "../model/theme"
import { storedPreference } from "./stored-preference"

const themePreference = storedPreference({
  key: "nessa.desktop.theme",
  event: "nessa:desktop-theme",
  parse: parseDesktopTheme,
})

export const useThemePreference = themePreference.usePreference

export function useThemeOnDocument(): void {
  const [theme] = useThemePreference()
  useLayoutEffect(() => {
    document.documentElement.dataset.desktopTheme = theme
  }, [theme])
}
