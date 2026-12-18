import assert from "node:assert/strict"
import { gateway, story } from "../../src/index.ts"
import { startPreviewServer } from "../preview-server.ts"
import { exerciseOrgPage } from "../pages/org-page.ts"

export default story(
  {
    rule: "ENTORG-015",
    scenario: "org-page-switches-and-leave-lifecycle",
    needs: ["world.local", "world.window.chromium", "world.window.webkit"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const preview = await startPreviewServer(abort)
    try {
      for (const engine of ["chromium", "webkit"] as const) {
        const window = await people.owner.window(engine)
        try {
          const browser = window.page.context().browser()
          assert.ok(browser, `${engine}: browser handle available`)
          const context = await browser.newContext({
            viewport: { width: 760, height: 800 },
          })
          try {
            await exerciseOrgPage(await context.newPage(), preview.url, abort, engine)
          } finally {
            await context.close()
          }
        } finally {
          await window.close()
        }
      }
    } finally {
      await preview.close()
    }
  },
)
