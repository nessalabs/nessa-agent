import assert from "node:assert/strict"
import type { Page } from "playwright"
import { type CheckContext, waitFor } from "../src/index.ts"

const LAYOUTS = [
  { layout: "columns", variant: "channels", gap: 1 },
  { layout: "sidebar", variant: "tree", gap: 0 },
] as const

const PINS = ["first.html", "second.html"].map((name) => ({
  sessionId: "local:pinned-chat",
  gatewayId: "local",
  artifactId: `artifact-${name}`,
  name,
  mimeType: "text/html",
  size: 1,
}))

async function readRows(page: Page, variant: string) {
  return page.evaluate((variant) => {
    const sidebar = document.querySelector(
      `.workspace-sidebar[data-variant="${variant}"] .workspace-sidebar-scroll`,
    )
    if (!sidebar) return []
    return Array.from(sidebar.querySelectorAll("li"), (row) => {
      const { left, top, width, height } = row.getBoundingClientRect()
      const list = row.parentElement
      return {
        name:
          row
            .querySelector('[data-slot="sidebar-menu-item-label"]')
            ?.textContent?.trim() ?? "",
        marker: getComputedStyle(row).listStyleType,
        listed: list?.matches("ul, ol") ?? false,
        place: list?.matches(".workspace-top-rows")
          ? "top"
          : list?.getAttribute("aria-label") === "Pinned files"
            ? "pinned"
            : "channels",
        left,
        top,
        width,
        height,
      }
    })
  }, variant)
}

type Row = Awaited<ReturnType<typeof readRows>>[number]

function standsInSteps(where: string, rows: readonly Row[], gap: number) {
  const [first] = rows
  for (const [index, row] of rows.entries()) {
    assert.ok(
      Math.abs(row.left - first.left) <= 0.5 && Math.abs(row.width - first.width) <= 0.5,
      `${where}: "${row.name}" is at ${row.left}, ${row.width} wide, "${first.name}" at ${first.left}, ${first.width} wide`,
    )
    if (index === 0) continue
    const before = rows[index - 1]
    const between = row.top - before.top - before.height
    assert.ok(
      Math.abs(between - gap) <= 0.5,
      `${where}: ${between} between "${before.name}" and "${row.name}", not ${gap}`,
    )
  }
}

export async function rowsShowNoBullets(
  browser: "chromium" | "webkit",
  { people, abort }: Pick<CheckContext, "people" | "abort">,
) {
  const { page } = await people.owner.window(browser, { host: "desktop" })
  await page.setViewportSize({ width: 1440, height: 900 })
  for (const { layout, variant, gap } of LAYOUTS) {
    await page.evaluate(
      ({ layout, pins }) => {
        window.localStorage.setItem("nessa.desktop.workspace-layout", layout)
        window.localStorage.setItem(
          "nessa.desktop.workspace.output-pins",
          JSON.stringify(pins),
        )
      },
      { layout, pins: PINS },
    )
    await page.reload()
    const rows = await waitFor(
      () => readRows(page, variant),
      (found) =>
        ["Library", ...PINS.map(({ name }) => name)].every((wanted) =>
          found.some(({ name }) => name === wanted),
        ),
      abort,
      `the ${layout} layout's top rows and pinned files`,
    )
    assert.deepEqual(
      rows.filter(({ marker, listed }) => marker !== "none" || !listed),
      [],
      `${layout}: rows with a bullet or outside a list`,
    )
    const top = rows.filter(({ place }) => place === "top")
    const pinned = rows.filter(({ place }) => place === "pinned")
    assert.deepEqual(
      pinned.map(({ name }) => name),
      PINS.map(({ name }) => name),
    )
    assert.deepEqual(
      top.slice(0, 3).map(({ name }) => name),
      ["Agents", "Decisions", "Library"],
    )
    standsInSteps(`${layout}, top rows`, top, gap)
    standsInSteps(`${layout}, pinned files`, pinned, 0)
    standsInSteps(
      `${layout}, top row to pinned file`,
      [top[top.length - 1], pinned[0]],
      gap,
    )
  }
}
