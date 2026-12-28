import {
  css,
  librarySources,
  FOLDER,
  libraryActions,
  libraryTabSources,
  openIssuesLibrary,
  openLibraryTab,
  openLibrary,
} from "../shared.mjs"

async function openFilter(page, filter) {
  await page.locator("[data-library-filters]").click()
  await page.locator(`[data-library-filter="${filter}"]`).click()
}

export const screens = [
  {
    name: "library-grid",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: openLibrary,
    sources: librarySources,
  },
  libraryActions("folders", async () => {}),
  libraryActions("card-menu", async (page) => {
    await page.locator("[data-library-card]").first().click({ button: "right" })
    await page.getByRole("menuitem").first().waitFor()
  }),
  libraryActions("page-menu", async (page) => {
    await page.locator(".library-title").click({ button: "right" })
    await page.getByRole("menuitem").first().waitFor()
  }),
  libraryActions("copy-box", async (page) => {
    await page.locator("[data-library-add]").click()
    await page.getByRole("menuitem", { name: "Copy from a link…" }).click()
    await page.getByRole("textbox", { name: "Link to the app" }).waitFor()
  }),
  libraryActions("naming", async (page) => {
    await page.locator(FOLDER).first().focus()
    await page.keyboard.press("F2")
    await page.locator('[data-slot="folder-tile-field"]').waitFor()
  }),
  libraryActions("naming-refused", async (page) => {
    await page.locator(FOLDER).first().focus()
    await page.keyboard.press("F2")
    await page.locator('[data-slot="folder-tile-field"]').fill("a/b")
    await page.keyboard.press("Enter")
    await page.getByText("Couldn’t use that name").waitFor()
  }),
  libraryActions("rename", async (page) => {
    await page.locator("[data-library-card]").first().click({ button: "right" })
    await page.getByRole("menuitem", { name: "Rename", exact: true }).click()
    await page.getByRole("textbox", { name: "Name" }).fill("a/b")
    await page.getByRole("alert").waitFor()
  }),
  libraryActions("where-menu", async (page) => {
    await openFilter(page, "where")
    await page.getByRole("menuitemradio").first().waitFor()
  }),
  libraryActions("list", async (page) => {
    await page.getByRole("radio", { name: "List" }).click()
    await page.locator("[data-library-results='list']").waitFor()
  }),
  libraryActions("in-folder", async (page) => {
    await page.locator(FOLDER).first().click()
    await page.locator(".library-crumb-back").waitFor()
  }),
  libraryActions("phone-list", async (page) => {
    await page.getByRole("radio", { name: "List" }).click()
    await page.setViewportSize({ width: 390, height: 844 })
    await page.locator("[data-library-results='list']").waitFor()
  }),
  {
    name: "library-type-menu",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openLibrary(page)
      await openFilter(page, "type")
      await page.getByRole("menuitemradio").first().waitFor()
    },
    sources: librarySources,
  },
  {
    name: "library-app-menu",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openLibrary(page)
      await openFilter(page, "app")
      await page.getByRole("menuitemradio").first().waitFor()
    },
    sources: librarySources,
  },
  {
    name: "library-list",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openLibrary(page)
      await page.getByRole("radio", { name: "List" }).click()
      await page.locator("[data-library-results='list']").waitFor()
    },
    sources: librarySources,
  },
  {
    name: "library-projects",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openLibrary(page)
      await page.getByRole("tab", { name: "Projects" }).click()
      await page.locator("[data-library-folder]").first().waitFor()
    },
    sources: librarySources,
  },
  {
    name: "issues-library",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: openIssuesLibrary,
    sources: [
      ...librarySources,
      "src/desktop/issues/ui/project-page.",
      "src/desktop/issues/ui/issues-sidebar.tsx",
      "src/desktop/issues/ui/issue-glyphs.tsx",
    ],
  },
  {
    name: "library-artifact-tab",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: openLibraryTab,
    sources: libraryTabSources,
  },
  {
    name: "library-artifact-tab-chat",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openLibraryTab(page)
      await page.getByRole("button", { name: "Show chat" }).click()
      await page.locator(".artifact-tab-chat").waitFor()
    },
    sources: libraryTabSources,
  },
  {
    name: "library-new-tab",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openIssuesLibrary(page)
      await page.keyboard.press("ControlOrMeta+KeyT")
      await page.locator(".library-new-tab").waitFor()
    },
    sources: libraryTabSources,
  },
]
