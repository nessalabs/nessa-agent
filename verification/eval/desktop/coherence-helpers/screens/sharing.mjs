import { css, sharingSources, sharingScreens } from "../shared.mjs"

export const screens = [
  ...sharingScreens.map(([name, cloud, ready, ...steps]) => ({
    name: `sharing-${name}`,
    page: `/desktop.html?cloud=${cloud}`,
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      for (const step of steps) await page.locator(step).first().click()
      await page.locator(ready).first().waitFor()
      await page.waitForTimeout(600)
    },
    sources: sharingSources,
  })),
  ...["who it is shared with", "who it can be shared with"].map((shown, at) => ({
    name: `share-dialog${at === 0 ? "" : "-offers"}`,
    page: "/shares-preview.html?view=share",
    ready: ".shares-dialog .shares-row",
    size: { width: 1280, height: 800 },
    open: async (page) => {
      if (at === 0) await page.locator("[data-share-find]").blur()
      else await page.locator("[data-share-find]").click()
      await page.waitForTimeout(400)
    },
    sources: [
      "src/desktop/shares/ui/share-dialog.tsx",
      "src/desktop/shares/ui/share-row.tsx",
      "src/desktop/shares/ui/shares.css",
    ],
  })),
]
