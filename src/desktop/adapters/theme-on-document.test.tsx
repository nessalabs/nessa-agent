// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, it } from "vitest"
import { useThemeOnDocument } from "./theme-on-document"

afterEach(() => {
  localStorage.clear()
  delete document.documentElement.dataset.desktopTheme
})

it("[SCHEME-003|test|saved-theme-ignored] wears Graphite where another theme was saved before", async () => {
  localStorage.setItem("nessa.desktop.theme", "ocean")
  function Page() {
    useThemeOnDocument()
    return null
  }
  const root = createRoot(document.createElement("div"))
  await act(async () => root.render(<Page />))
  expect(document.documentElement.dataset.desktopTheme).toBe("graphite")
  await act(async () => root.unmount())
})
