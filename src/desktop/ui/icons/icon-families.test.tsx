// @vitest-environment jsdom
import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it } from "vitest"
import { DesktopIconFamilyProvider } from "./icon-families"
import { DesktopIcon } from "./icon-provider"

afterEach(() => localStorage.clear())

it("[SCHEME-003|test|saved-icons-ignored] draws Nessa's own icons where Lucide was saved before", () => {
  localStorage.setItem("nessa.desktop.icon-family", "lucide")
  const markup = renderToStaticMarkup(
    <DesktopIconFamilyProvider>
      <DesktopIcon name="sidebar" />
    </DesktopIconFamilyProvider>,
  )
  expect(markup).toContain('viewBox="0 0 20 20"')
  expect(markup).not.toContain("lucide")
})

it("[SCHEME-003|test|family-switched-in-code] draws the family it is given", () => {
  const markup = renderToStaticMarkup(
    <DesktopIconFamilyProvider family="lucide">
      <DesktopIcon name="sidebar" />
    </DesktopIconFamilyProvider>,
  )
  expect(markup).toContain("lucide-panel-left")
})
