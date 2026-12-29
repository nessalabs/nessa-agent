import type { Page } from "playwright"
import type { CheckContext } from "../src/index.ts"
import { answerBrowserPane } from "./coherence-helpers/shared.mjs"

export type Engine = "chromium" | "webkit"

export async function sampleIssuesWindow(
  engine: Engine,
  { people }: Pick<CheckContext, "people">,
): Promise<Page> {
  const opened = await people.owner.window(engine)
  const page = await opened.page.context().newPage()
  await page.addInitScript(() =>
    window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
  )
  await page.setViewportSize({ width: 1440, height: 800 })
  await page.goto(new URL("/desktop.html?cloud=library-all", opened.page.url()).href)
  await page.locator(".issues-side").waitFor({ timeout: 15_000 })
  return page
}

export async function openSampleHistory(page: Page): Promise<void> {
  await answerBrowserPane(page)
  await page.locator(".issues-side .issues-side-new").click()
  const field = page.locator(".project-new-tab-field input:visible")
  await field.fill("example.com")
  await page.keyboard.press("Enter")
  await page
    .locator(".project-browser:not([hidden])")
    .getByRole("button", { name: "More", exact: true })
    .click()
  await page.getByRole("menuitem", { name: "History", exact: true }).click()
  await page.locator(".project-history:visible").waitFor()
}
