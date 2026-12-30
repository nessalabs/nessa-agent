import type { Page } from "playwright"
import { waitFor } from "../../src/index.ts"

export async function typeInDocument(
  page: Page,
  words: string,
  abort: AbortSignal,
  after?: string,
) {
  const content = page.locator(".nessa-document-content")
  await waitFor(
    () => page.locator("[data-artifact-live]").getAttribute("data-artifact-live"),
    (at) => at === "shared",
    abort,
    "the document to be live",
  )
  await page.locator('[data-artifact-action="edit"]').click()
  await waitFor(
    () => content.getAttribute("contenteditable"),
    (editable) => editable === "true",
    abort,
    "the text to take typing",
  )
  const paragraph = content.locator("p", after === undefined ? {} : { hasText: after })
  await paragraph.first().click()
  await page.keyboard.press("End")
  await page.keyboard.type(words)
}
