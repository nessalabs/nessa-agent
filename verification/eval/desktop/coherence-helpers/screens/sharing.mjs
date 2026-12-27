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
]
