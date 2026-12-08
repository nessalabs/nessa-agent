import type { Page } from "playwright"

export type SubRows = {
  readonly count: string | null
  readonly meter: string | null
  readonly rows: readonly { readonly status: string | null; readonly title: string }[]
}

export async function subRows(page: Page): Promise<SubRows> {
  return page.locator(".issues-page .issue-subs").evaluate((section) => ({
    count: section.querySelector(".issue-subs-count")?.textContent ?? null,
    meter: section.querySelector("[role='meter']")?.getAttribute("aria-valuenow") ?? null,
    rows: Array.from(section.querySelectorAll(".issue-sub")).map((row) => ({
      status: row.getAttribute("data-status"),
      title: row.querySelector(".issue-sub-title")?.textContent ?? "",
    })),
  }))
}

export async function subRowsRead(
  page: Page,
  want: SubRows,
  what: string,
): Promise<void> {
  await page.locator(".issues-page .issue-subs").waitFor({ timeout: 10_000 })
  await page
    .waitForFunction(
      (want) => {
        const section = document.querySelector(".issues-page .issue-subs")
        const rows = Array.from(section?.querySelectorAll(".issue-sub") ?? []).map(
          (row) => ({
            status: row.getAttribute("data-status"),
            title: row.querySelector(".issue-sub-title")?.textContent ?? "",
          }),
        )
        return (
          section?.querySelector(".issue-subs-count")?.textContent === want.count &&
          section?.querySelector("[role='meter']")?.getAttribute("aria-valuenow") ===
            want.meter &&
          JSON.stringify(rows) === JSON.stringify(want.rows)
        )
      },
      want,
      { timeout: 15_000 },
    )
    .catch(async () => {
      throw new Error(
        `${what}: the sub-issues read ${JSON.stringify(await subRows(page))}`,
      )
    })
}
