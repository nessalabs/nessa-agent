import type { Locator, Page } from "playwright"

export const NEW_PROJECT = ".new-project"

const escapeRegex = (value: string) => value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")

export async function openNewProject(page: Page, timeout: number): Promise<Locator> {
  const head = page.locator(".workspace-sidebar .workspace-section-head").first()
  await head.hover({ timeout })
  await head.locator(".workspace-section-add").click({ timeout })
  const dialog = page.locator(NEW_PROJECT)
  await dialog.getByRole("textbox", { name: "Name" }).waitFor({ timeout })
  return dialog
}

export async function fillNewProject(
  dialog: Locator,
  options: {
    readonly name: string
    readonly notes?: string
    readonly owner?: string
  },
  timeout: number,
): Promise<void> {
  await dialog.getByRole("textbox", { name: "Name" }).fill(options.name, { timeout })
  if (options.notes !== undefined)
    await dialog
      .getByRole("textbox", { name: "Instructions" })
      .fill(options.notes, { timeout })
  const owner = dialog.getByRole("radio", {
    name: new RegExp(`^${escapeRegex(options.owner ?? "Just you")}`),
  })
  if (options.owner !== undefined || (await owner.count()) > 0)
    await owner.click({ timeout })
}

export async function createNewProject(
  page: Page,
  options: {
    readonly name: string
    readonly notes?: string
    readonly owner?: string
  },
  timeout: number,
): Promise<void> {
  const dialog = await openNewProject(page, timeout)
  await fillNewProject(dialog, options, timeout)
  await dialog.getByRole("button", { name: /^Create project/ }).click({ timeout })
  await dialog.waitFor({ state: "detached", timeout })
}

export async function pickProjectFolder(
  page: Page,
  dialog: Locator,
  choice: string,
  timeout: number,
): Promise<void> {
  await dialog.locator(".new-project-where").click({ timeout })
  await page.getByRole("menuitemradio", { name: choice, exact: true }).click({ timeout })
}
