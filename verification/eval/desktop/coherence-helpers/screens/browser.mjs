import { css, openProjectBrowser, dragBrowserBeside } from "../shared.mjs"

const bookmarksPage = [
  "src/desktop/issues/ui/project-bookmarks",
  "src/desktop/issues/ui/bookmark-drag.ts",
]

const somePages = [
  ["https://news.test/", "Morning news", "Bookmarks"],
  ["https://docs.test/rust/book", "The Rust book", "Reading"],
  ["https://blog.test/a-long-post", "A post on how lists are kept in order", "Reading"],
  ["https://mail.test/", "Mail", "Bookmarks"],
  ["https://charts.test/", "Charts for the team", "Work"],
].map(([url, name, folder], at) => ({ id: `${at}`, url, name, folder }))

async function openBookmarks(page, pages = somePages) {
  await page.evaluate(
    (kept) => window.localStorage.setItem("nessa.browser-bookmarks", kept),
    JSON.stringify(pages),
  )
  await openProjectBrowser(page)
  const bar = page.locator(".project-browser .workspace-browser-toolbar")
  await bar.getByRole("button", { name: "More", exact: true }).click()
  await page.getByRole("menuitem", { name: "Bookmarks", exact: true }).press("Enter")
  await page.getByRole("menuitem", { name: "Show all bookmarks" }).click()
  await page.getByRole("heading", { name: "Bookmarks" }).waitFor()
}

export const screens = [
  {
    name: "project-browser-tab",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: openProjectBrowser,
    sources: [
      "src/desktop/browser/browser-surface.tsx",
      "src/desktop/browser/browser-view.css",
      "src/desktop/browser/browser-view.tsx",
      "src/desktop/browser/browser-failure.tsx",
      "src/desktop/browser/sample-browser.tsx",
    ],
  },
  {
    name: "sidebar-pages-playing",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.evaluate(() => {
        window.__coherenceLoud = true
      })
      await openProjectBrowser(page)
      const field = page.locator(".project-new-tab-field input:visible")
      const signs = page.locator(".issues-side .issues-side-playing")
      const visit = async (opens) => {
        await opens.click()
        await field.fill("example.com")
        await page.keyboard.press("Enter")
        await field.waitFor({ state: "detached" })
      }
      await visit(page.locator(".issues-side .issues-side-new"))
      await signs.nth(1).waitFor()
      await visit(page.locator(".issues-side .issues-side-new"))
      await signs.nth(2).waitFor()
      await visit(page.locator(".issues-add:visible").first())
      await page
        .locator('.issues-side-space-count[aria-label="2 tabs, playing sound"]')
        .waitFor()
    },
    sources: ["src/desktop/issues/ui/kept-pages.tsx"],
  },
  {
    name: "project-browser-page-returning",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      const field = page.locator(".project-new-tab-field input:visible")
      const tabs = page.locator(".issues-side [data-space]", {
        hasText: "Example Domain",
      })
      for (const at of [0, 1, 2]) {
        await page.locator(".issues-side .issues-side-new").click()
        await field.fill("example.com")
        await page.keyboard.press("Enter")
        await field.waitFor({ state: "detached" })
        await tabs.nth(at).waitFor()
      }
      await page.evaluate(() => {
        window.__coherencePicture =
          "data:image/svg+xml," +
          encodeURIComponent(
            '<svg xmlns="http://www.w3.org/2000/svg" width="1182" height="807"><rect width="100%" height="100%" fill="#0d1117"/><circle cx="160" cy="160" r="80" fill="#8b949e"/></svg>',
          )
      })
      const left = page.locator('.project-browser:not([hidden]) [data-cover="left-page"]')
      await page
        .locator(".issues-side [data-space]", { hasText: "example.com" })
        .first()
        .click()
      await left.waitFor()
    },
    sources: [
      "src/desktop/browser/browser-runtime.tsx",
      "src/desktop/browser/browser-surface.tsx",
    ],
  },
  {
    name: "project-browser-address",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.locator('.project-browser button[aria-label="Web address"]').click()
      await page.locator('.browser-address-surface [role="option"]').first().waitFor()
      await page
        .locator(".browser-address-rows[data-browser-held]")
        .waitFor({ state: "detached" })
    },
    sources: ["src/desktop/browser/address-bar."],
  },
  {
    name: "link-preview-project",
    page: "/__lightbox/?state=window-link-pop-up--project-view",
    ready: "[data-link-preview]",
    size: { width: 1280, height: 800 },
    sources: [
      "src/desktop/workspace/ui/link-preview/",
      "src/desktop/issues/adapters/store/link-landing.ts",
    ],
  },
  {
    name: "link-preview-panel",
    page: "/__lightbox/?state=window-link-pop-up--three-panes",
    ready: "[data-link-preview]",
    size: { width: 1280, height: 800 },
    sources: [
      "src/desktop/workspace/ui/link-preview/",
      "src/desktop/workspace/adapters/store/link-commands.ts",
    ],
  },
  ...["empty", "written"].map((state) => ({
    name: `browser-element-comment-${state}`,
    page: `/__lightbox/?state=browser-comment-on-an-element--${state}`,
    ready: "[data-quote-card]",
    size: { width: 1440, height: 1000 },
    sources: [
      "src/desktop/browser/pointing.css",
      "src/desktop/browser/pointing.states.tsx",
      "src/desktop/browser/use-pointing.tsx",
      "src/desktop/ui/quote-card.",
    ],
  })),
  {
    name: "browser-site-window-sign-in",
    page: "/__lightbox/?state=browser-site-window--sign-in",
    ready: "[data-popup-window]",
    size: { width: 1280, height: 800 },
    sources: ["src/desktop/browser/popup-window", "src/desktop/browser/page-cover-image"],
  },
  {
    name: "browser-site-window-long-address",
    page: "/__lightbox/?state=browser-site-window--long-address",
    ready: "[data-popup-window]",
    size: { width: 1280, height: 800 },
    sources: ["src/desktop/browser/popup-window", "src/desktop/browser/page-cover-image"],
  },
  {
    name: "browser-swipe-back",
    page: "/__lightbox/?state=browser-swipe-between-pages--back",
    ready: '[data-page-swipe="pull"]',
    size: { width: 1440, height: 900 },
    open: (page) => page.waitForTimeout(2_400),
    sources: ["src/desktop/browser/page-swipe"],
  },
  {
    name: "browser-swipe-pages-before",
    page: "/__lightbox/?state=browser-swipe-between-pages--pages-before",
    ready: '[data-page-swipe="list"]',
    size: { width: 1440, height: 900 },
    open: (page) => page.waitForTimeout(2_400),
    sources: ["src/desktop/browser/page-swipe"],
  },
  {
    name: "browser-swipe-pages-after",
    page: "/__lightbox/?state=browser-swipe-between-pages--pages-after",
    ready: '[data-page-swipe="list"]',
    size: { width: 1440, height: 900 },
    open: (page) => page.waitForTimeout(2_400),
    sources: ["src/desktop/browser/page-swipe"],
  },
  {
    name: "project-browser-split",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await dragBrowserBeside(page)
    },
    sources: [
      "src/desktop/browser/page-slot.tsx",
      "src/desktop/workspace/ui/panes/browser-pane.tsx",
      "src/desktop/workspace/ui/panes/pane-grid.tsx",
      "src/desktop/workspace/ui/panes/panes.css",
      "src/desktop/issues/ui/project-page.",
    ],
  },
  {
    name: "browser-bookmark-card",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.getByRole("button", { name: /^Bookmark this page/ }).click()
      await page.getByRole("dialog", { name: "Bookmark added" }).waitFor()
    },
    sources: [
      "src/desktop/browser/bookmark",
      "src/desktop/browser/browser-view.css",
      "src/desktop/ui/pointed-card",
    ],
  },
  {
    name: "browser-bookmarks-menu",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.getByRole("button", { name: /^Bookmark this page/ }).click()
      await page.getByRole("dialog", { name: "Bookmark added" }).waitFor()
      await page.keyboard.press("Enter")
      const bar = page.locator(".project-browser .workspace-browser-toolbar")
      await bar.getByRole("button", { name: "More", exact: true }).click()
      await page.getByRole("menuitem", { name: "Bookmarks", exact: true }).hover()
      await page.locator(".workspace-browser-bookmarks").waitFor()
    },
    sources: [
      "src/desktop/browser/bookmark-menu.tsx",
      "src/desktop/browser/browser-menu.tsx",
    ],
  },
  {
    name: "browser-page-row-card",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.locator(".issues-side .issues-side-new").click()
      await page.locator(".project-new-tab-field input").fill("example.com")
      await page.keyboard.press("Enter")
      await page.locator(".issues-side [data-space]").first().hover()
      await page.locator(".page-row-card").waitFor()
    },
    sources: [
      "src/desktop/issues/ui/page-row-card.tsx",
      "src/desktop/issues/ui/general-tabs.tsx",
    ],
  },
  {
    name: "project-browser-split-narrow",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 800 },
    open: async (page) => {
      await openProjectBrowser(page)
      await dragBrowserBeside(page)
      await page.setViewportSize({ width: 800, height: 800 })
      const bar = page.locator(".workspace-browser-pane .workspace-browser-toolbar")
      const add = page.locator(".workspace-titlebar-extra .issues-add")
      await bar.getByRole("button", { name: "Close pane" }).hover()
      const [close, corner] = await Promise.all([
        bar.getByRole("button", { name: "Close pane" }).boundingBox(),
        add.boundingBox(),
      ])
      if (close.x + close.width > corner.x)
        throw new Error("the split bar's controls run under Add")
    },
    sources: [
      "src/desktop/browser/browser-view.css",
      "src/desktop/issues/ui/project-page.css",
    ],
  },
  {
    name: "project-browser-private-narrow",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 800 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.getByRole("button", { name: "Private browsing" }).click()
      await page.locator(".project-tab[data-private]").waitFor()
      await page.setViewportSize({ width: 760, height: 800 })
      await page
        .locator(".project-browser:not([hidden])")
        .getByRole("button", { name: "Leave private browsing" })
        .waitFor()
    },
    sources: ["src/desktop/browser/browser-view.css"],
  },
  {
    name: "project-browser-downloads",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.getByRole("button", { name: "Downloads" }).click()
      await page
        .getByRole("dialog", { name: "Downloads" })
        .getByText("installer.dmg")
        .waitFor()
    },
    sources: [
      "src/desktop/browser/browser-downloads.tsx",
      "src/desktop/browser/browser-surface.tsx",
      "src/desktop/browser/browser-view.css",
    ],
  },
  {
    name: "project-browser-menu",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.getByRole("button", { name: "More" }).click()
      await page.locator("[data-browser-menu]").waitFor()
    },
    sources: [
      "src/desktop/browser/browser-menu.tsx",
      "src/desktop/browser/browser-view.css",
    ],
  },
  {
    name: "project-browser-clear",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.getByRole("button", { name: "More" }).click()
      await page.getByRole("menuitem", { name: "Clear browsing data…" }).click()
      await page.getByRole("dialog", { name: "Clear browsing data" }).waitFor()
    },
    sources: ["src/desktop/browser/clear-browsing.tsx"],
  },
  {
    name: "project-browser-history",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.getByRole("button", { name: "More" }).click()
      await page.getByRole("menuitem", { name: "History" }).click()
      await page.locator(".project-history-item").first().waitFor()
      await page.locator(".project-history-item").first().hover()
    },
    sources: [
      "src/desktop/issues/ui/project-history.tsx",
      "src/desktop/issues/ui/project-history.css",
    ],
  },
  {
    name: "project-browser-history-empty",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.evaluate(() => {
        window.__coherenceNoHistory = true
      })
      await page.getByRole("button", { name: "More" }).click()
      await page.getByRole("menuitem", { name: "History" }).click()
      await page.getByText("No history yet").waitFor()
    },
    sources: [
      "src/desktop/issues/ui/project-history.tsx",
      "src/desktop/issues/ui/project-history.css",
    ],
  },
  {
    name: "project-bookmarks",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openBookmarks(page)
      await page.locator(".project-bookmarks-row").nth(1).hover()
    },
    sources: bookmarksPage,
  },
  {
    name: "project-bookmarks-carried",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openBookmarks(page)
      const rows = page.locator(".project-bookmarks-row")
      const from = await rows.nth(0).boundingBox()
      const to = await rows.nth(2).boundingBox()
      await page.mouse.move(from.x + 200, from.y + 24)
      await page.mouse.down()
      await page.mouse.move(to.x + 224, to.y + 46, { steps: 8 })
      await page.locator(".project-bookmarks-gap").waitFor()
    },
    sources: bookmarksPage,
  },
  {
    name: "project-bookmarks-naming",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openBookmarks(page)
      await page.getByRole("button", { name: "New folder" }).click()
      await page.getByLabel("Folder name").waitFor()
    },
    sources: bookmarksPage,
  },
  {
    name: "project-bookmarks-empty",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openBookmarks(page, [])
      await page.getByText("No bookmarks yet").waitFor()
    },
    sources: bookmarksPage,
  },
  {
    name: "project-browser-private",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openProjectBrowser(page)
      await page.getByRole("button", { name: "Private browsing" }).click()
      await page.locator(".project-tab[data-private]").waitFor()
    },
    sources: [
      "src/desktop/browser/browser-surface.tsx",
      "src/desktop/issues/ui/project-page.css",
      "src/desktop/issues/ui/browser-tab.tsx",
      "src/desktop/issues/ui/project-page.tsx",
      "src/desktop/issues/ui/tab-button.tsx",
      "src/desktop/issues/ui/tab-faces.tsx",
      "src/desktop/issues/ui/tab-label.tsx",
      "src/desktop/issues/ui/tab-list.tsx",
      "src/desktop/issues/ui/tab-strip.tsx",
    ],
  },
  {
    name: "browser-card-read",
    page: "/__lightbox/?state=transcript-approval-card--browser-read",
    ready: ".workspace-approval-head",
    size: { width: 1280, height: 800 },
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/approval-card.states.tsx",
    ],
  },
  {
    name: "browser-card-open",
    page: "/__lightbox/?state=transcript-approval-card--browser-open",
    ready: ".workspace-approval-head",
    size: { width: 1280, height: 800 },
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/approval-card.states.tsx",
    ],
  },
  {
    name: "browser-card-act",
    page: "/__lightbox/?state=transcript-approval-card--browser-act",
    ready: ".workspace-approval-head",
    size: { width: 1280, height: 800 },
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/approval-card.states.tsx",
    ],
  },
  {
    name: "browser-card-tab-list",
    page: "/__lightbox/?state=transcript-approval-card--browser-tab-list",
    ready: ".workspace-approval-head",
    size: { width: 1280, height: 800 },
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/approval-card.states.tsx",
    ],
  },
  {
    name: "browser-notice",
    page: "/__lightbox/?state=browser-notices--passkey",
    ready: ".workspace-browser-notice",
    size: { width: 1280, height: 800 },
    sources: [
      "src/desktop/browser/browser-notices.tsx",
      "src/desktop/browser/browser-notices.css",
      "src/desktop/browser/browser-notices.states.tsx",
    ],
  },
  {
    name: "browser-notice-narrow",
    page: "/__lightbox/?state=browser-notices--passkey",
    ready: ".workspace-browser-notice",
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await page.keyboard.press("1")
    },
    check: async (page) =>
      page
        .locator(".workspace-browser-notice")
        .first()
        .evaluate((row) => {
          const icon = row.querySelector("svg")
          const text = row.querySelector(".workspace-browser-notice-text")
          if (!icon || !text) return ["The icon or the words are missing"]
          const range = document.createRange()
          range.selectNodeContents(text)
          const first = range.getClientRects()[0]
          const mark = icon.getBoundingClientRect()
          const centre = mark.top + mark.height / 2
          const cross = row
            .querySelector("[aria-label='Dismiss']")
            ?.getBoundingClientRect()
          const found = []
          if (Math.abs(centre - (first.top + first.bottom) / 2) > 1)
            found.push("The icon is not on the first line of the notice")
          if (!cross || Math.abs(centre - (cross.top + cross.bottom) / 2) > 0.6)
            found.push("Dismiss is not level with the icon")
          return found
        }),
    sources: [
      "src/desktop/browser/browser-notices.tsx",
      "src/desktop/browser/browser-notices.css",
      "src/desktop/browser/browser-notices.states.tsx",
    ],
  },
  {
    name: "browser-tab-bar",
    page: "/__lightbox/?state=transcript-browser-ask--tab-bar",
    ready: ".workspace-browser-ask",
    size: { width: 1280, height: 800 },
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/browser-approval.states.tsx",
    ],
  },
  {
    name: "browser-tab-bar-narrow",
    page: "/__lightbox/?state=transcript-browser-ask--tab-bar",
    ready: ".workspace-browser-ask",
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await page.keyboard.press("1")
    },
    check: async (page) =>
      page
        .locator(".workspace-browser-ask")
        .first()
        .evaluate((row) => {
          const icon = row.querySelector(".workspace-approval-mark")
          const text = row.querySelector(".workspace-browser-ask-head")
          if (!icon || !text) return ["The icon or the words are missing"]
          const range = document.createRange()
          range.selectNodeContents(text)
          const lines = [...range.getClientRects()]
          const first = lines.reduce(
            (top, line) => (line.top < top.top ? line : top),
            lines[0],
          )
          const mark = icon.getBoundingClientRect()
          const centre = mark.top + mark.height / 2
          return centre >= first.top && centre <= first.bottom
            ? []
            : [
                `The icon centre ${centre} is off the first line ${first.top}-${first.bottom}`,
              ]
        }),
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/browser-approval.states.tsx",
    ],
  },
  {
    name: "browser-tab-bar-refused",
    page: "/__lightbox/?state=transcript-browser-ask--tab-bar-answer-refused",
    ready: ".workspace-browser-ask-failure",
    size: { width: 1280, height: 800 },
    check: async (page) =>
      page
        .locator(".workspace-browser-ask")
        .first()
        .evaluate((row) => {
          const failure = row.querySelector(".workspace-browser-ask-failure")
          const head = row.querySelector(".workspace-browser-ask-head > :first-child")
          if (!failure || !head) return ["The head or the failure line is missing"]
          const left = (node) => {
            const range = document.createRange()
            range.selectNodeContents(node)
            return Math.min(...[...range.getClientRects()].map((line) => line.left))
          }
          const found = []
          if (Math.abs(left(failure) - left(head)) > 0.5)
            found.push("The failure line does not start where the head text starts")
          const size = (node) => parseFloat(getComputedStyle(node).fontSize)
          if (size(failure) > size(head))
            found.push("The failure line is larger than the head text")
          return found
        }),
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/browser-approval.states.tsx",
    ],
  },
  {
    name: "browser-tab-bar-refused-narrow",
    page: "/__lightbox/?state=transcript-browser-ask--tab-bar-answer-refused",
    ready: ".workspace-browser-ask-failure",
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await page.keyboard.press("1")
    },
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/browser-approval.states.tsx",
    ],
  },
  {
    name: "browser-folded-line-narrow",
    page: "/__lightbox/?state=transcript-browser-ask--folded-after-answers",
    ready: ".workspace-approval-folded",
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await page.keyboard.press("1")
    },
    check: async (page) =>
      page
        .locator(".workspace-approval-folded")
        .first()
        .evaluate((row) => {
          const icon = row.querySelector("svg")
          const text = row.querySelector("span")
          if (!icon || !text) return ["The icon or the words are missing"]
          const range = document.createRange()
          range.selectNodeContents(text)
          const lines = [...range.getClientRects()]
          const first = lines.reduce(
            (top, line) => (line.top < top.top ? line : top),
            lines[0],
          )
          const mark = icon.getBoundingClientRect()
          const centre = mark.top + mark.height / 2
          return centre >= first.top && centre <= first.bottom
            ? []
            : [
                `The icon centre ${centre} is off the first line ${first.top}-${first.bottom}`,
              ]
        }),
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/browser-approval.states.tsx",
    ],
  },
  {
    name: "browser-folded-line",
    page: "/__lightbox/?state=transcript-browser-ask--folded-after-answers",
    ready: ".workspace-approval-folded",
    size: { width: 1280, height: 800 },
    sources: [
      "src/desktop/workspace/ui/transcript/browser-approval.tsx",
      "src/desktop/workspace/ui/transcript/browser-approval.css",
      "src/desktop/workspace/ui/transcript/browser-approval.states.tsx",
    ],
  },
]
