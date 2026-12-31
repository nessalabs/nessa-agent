import {
  css,
  keys,
  sharesPreview,
  openProviderReview,
  SHARES,
  sharedProjectSources,
  appPaneSources,
  openAppPane,
  issuesLayout,
} from "../shared.mjs"

async function speakBeside(page, box) {
  const speak = page.locator(`${box} [data-speak]`).last()
  await speak.evaluate((button) => button.scrollIntoView({ block: "center" }))
  await speak.click()
  await page.locator('[data-speak="listening"]').waitFor()
  await page.waitForTimeout(600)
}

async function openTaskPage(page, row = page.locator('[id^="issue-row-"]').first()) {
  await page.keyboard.press(keys.settings)
  await page.locator(css.settingsCategory, { hasText: "Workspace" }).click()
  await page.getByRole("button", { name: "Layout", exact: true }).click()
  await page.getByRole("menuitemradio", { name: "Issues", exact: true }).click()
  await page.getByRole("button", { name: "Back to nessa Studio" }).first().click()
  await page.locator(css.settings).waitFor({ state: "detached" })
  await page.locator(".issues-side-nav button", { hasText: "Tasks" }).first().click()
  await page.getByRole("region", { name: "Tasks", exact: true }).waitFor()
  await row.click()
  await page.locator(".issues-view[data-showing=page] .issue-detail").waitFor()
}

export const screens = [
  {
    name: "issues-app-alone",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await issuesLayout(page)
      await openAppPane(page, "Student workspace")
      await page.locator(".workspace-app-pane .workspace-pane-header").hover()
    },
    sources: [...appPaneSources, "src/desktop/issues/ui/project-page.css"],
  },
  {
    name: "issues-sidebar",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await issuesLayout(page)
      await page.locator(".issues-side-new").first().click()
      await page.locator(".issues-side-row[data-space]").first().hover()
      await page.waitForTimeout(400)
    },
    check: (page) =>
      page.evaluate(() => {
        const centres = [...document.querySelectorAll(".issues-side-slot > *")].map(
          (mark) => {
            const box = mark.getBoundingClientRect()
            return (box.left + box.right) / 2
          },
        )
        const spread = Math.max(...centres) - Math.min(...centres)
        return spread <= 0.5
          ? []
          : [`the sidebar's icons and project badges are centred ${spread} px apart`]
      }),
    sources: [
      "src/desktop/issues/ui/issues-sidebar.",
      "src/desktop/issues/ui/general-tabs.tsx",
      "src/desktop/ui/app-face/",
    ],
  },
  {
    name: "issues-split-chats",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 520 },
    open: async (page) => {
      await issuesLayout(page)
      const names = ["Split panes for", "Titlebar traffic"]
      const pane = (name) => page.locator(`[data-pane-key][aria-label^="${name}"]`)
      await page.locator(".issues-side").getByText("desktop-app").first().click()
      await page.locator(".issues-add:visible").first().click()
      await page.getByRole("button", { name: "Chats", exact: true }).click()
      await page.locator(".project-chats").getByText(names[0]).first().click()
      await page
        .locator(".project-peek")
        .getByRole("button", { name: "Open as a tab" })
        .click()
      await pane(names[0]).hover()
      await pane(names[0]).getByRole("button", { name: "Pane actions" }).click()
      await page.getByRole("menuitem", { name: "Open beside" }).click()
      await page.getByRole("combobox").last().fill(names[1])
      await page.getByRole("option").filter({ hasText: names[1] }).first().click()
      await pane(names[1]).waitFor()
      const tab = await page
        .locator('.project-tabs [role="tab"][data-tab^="chat:"]')
        .boundingBox()
      const recents = await page.locator("[data-recents-zone]").first().boundingBox()
      await page.mouse.move(tab.x + 60, tab.y + tab.height / 2)
      await page.mouse.down()
      await page.mouse.move(tab.x + 60, tab.y + 60, { steps: 4 })
      await page.mouse.move(recents.x + 60, recents.y + recents.height / 2, { steps: 8 })
      await page.mouse.up()
      await page.locator(".project-page[data-stripless]").waitFor()
      await page.waitForTimeout(600)
      for (const name of names) {
        await pane(name).hover()
        await page.mouse.wheel(0, 300)
      }
      await page.waitForTimeout(600)
    },
    sources: [
      "src/desktop/issues/ui/project-page.css",
      "src/desktop/workspace/ui/panes/panes.css",
      "src/desktop/workspace/ui/panes/pane-header",
    ],
  },
  {
    name: "issues-project-menu",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await issuesLayout(page)
      await page
        .locator(".issues-side .issues-side-row", { hasText: "desktop-app" })
        .first()
        .click({ button: "right" })
      await page.getByRole("menuitem", { name: "Project settings…" }).waitFor()
    },
    sources: ["src/desktop/issues/ui/project-menu.tsx", "src/desktop/ui/menu/"],
  },
  {
    name: "issues-project-settings",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await issuesLayout(page)
      await page
        .locator(".issues-side .issues-side-row", { hasText: "desktop-app" })
        .first()
        .click({ button: "right" })
      await page.getByRole("menuitem", { name: "Project settings…" }).click()
      await page.getByRole("dialog").waitFor()
    },
    sources: ["src/desktop/workspace/ui/channel-settings/"],
  },
  {
    name: "issues-chat-menu-plugin-commands",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1280, height: 800 },
    open: async (page) => {
      await issuesLayout(page)
      await page.locator(".issues-side-new").click()
      const box = page.getByPlaceholder("Ask anything or enter a web address")
      await box.fill("Tidy the release notes")
      await box.press("Enter")
      const row = page.locator(".issues-side-row[data-space]").first()
      await row.waitFor()
      for (let tries = 0; tries < 20; tries += 1) {
        await row.click({ button: "right" })
        const names = await page.getByRole("menuitem").allTextContents()
        const commands = await page
          .locator("[data-chat-commands] [role=menuitem]")
          .allTextContents()
        if (commands.length > 0) {
          if (names.slice(-commands.length).join() !== commands.join())
            throw new Error(`a plugin's command comes before ${names.at(-1)}`)
          return
        }
        await page.keyboard.press("Escape")
        await page.waitForTimeout(500)
      }
      throw new Error("the new chat's menu has no plugin commands")
    },
    sources: [
      "src/desktop/workspace/ui/chat-commands.tsx",
      "src/desktop/issues/ui/general-tabs.tsx",
    ],
  },
  {
    name: "shared-with-you",
    page: `${sharesPreview.page}?view=list`,
    ready: sharesPreview.ready,
    size: { width: 1200, height: 800 },
    sources: [
      "shares-preview.html",
      `${SHARES}fixture/preview.tsx`,
      `${SHARES}ui/shared-with-you.tsx`,
      `${SHARES}ui/shared-with-you-row.tsx`,
      `${SHARES}ui/shares.css`,
    ],
  },
  {
    name: "shared-project-chats",
    page: `${sharesPreview.page}?view=project`,
    ready: sharesPreview.ready,
    size: { width: 1200, height: 800 },
    sources: sharedProjectSources,
  },
  {
    name: "shared-project-chats-unlisted-lead",
    page: `${sharesPreview.page}?view=project&lead=unlisted`,
    ready: sharesPreview.ready,
    size: { width: 1200, height: 800 },
    sources: sharedProjectSources,
  },
  {
    name: "shared-project-chats-failed",
    page: `${sharesPreview.page}?view=project&chats=failed`,
    ready: sharesPreview.ready,
    size: { width: 1200, height: 800 },
    sources: sharedProjectSources,
  },
  {
    name: "issue-provider-picker",
    page: "/issue-provider-preview.html?view=picker",
    ready: '[data-issue-source="nessa"]',
    size: { width: 760, height: 580 },
    open: async (page) => {
      await page.locator("[data-channel-issues] button").first().click()
      await page.locator('[data-value="provider"]').waitFor()
    },
    sources: [
      "issue-provider-preview.html",
      "src/desktop/issues/fixture/preview.tsx",
      "src/desktop/issues/ui/issue-source.tsx",
    ],
  },
  {
    name: "issue-provider-slot",
    page: "/issue-provider-preview.html?view=slot",
    ready: ".issue-detail-title",
    size: { width: 960, height: 720 },
    open: async (page) => {
      const frame = page.locator(".issue-provider-slot iframe")
      await frame.waitFor()
      await page
        .frameLocator(".issue-provider-slot iframe")
        .frameLocator("iframe")
        .locator('body[data-slot-state="shown"]')
        .waitFor()
    },
    sources: [
      "src/desktop/issues/fixture/preview.tsx",
      "src/desktop/issues/fixture/slot-page.ts",
      "src/desktop/issues/ui/provider-slot.tsx",
      "src/desktop/issues/ui/issues.css",
    ],
  },
  {
    name: "issue-provider-structured",
    page: "/issue-provider-preview.html?view=structured",
    ready: ".issue-provider-row",
    size: { width: 960, height: 720 },
    open: async (page) => {
      const row = page.locator(".issue-provider-row")
      const search = page.getByLabel("Search tasks")
      await search.fill("projectStatus")
      await row.waitFor({ state: "detached" })
      await search.fill("Review Documentation")
      await row.waitFor()
      if ((await row.count()) !== 1 || (await row.innerText()).includes("projectStatus"))
        throw new Error("Expected one provider task without serialized metadata")
      await row.click()
      const info = page.locator(".issue-provider-info")
      await info.waitFor()
      if ((await info.locator("div").first().innerText()) !== "Review · Documentation")
        throw new Error("Expected status and label in the task dialog")
    },
    sources: [
      "src/desktop/issues/model/issue-list.ts",
      "src/desktop/issues/ui/provider-cards.tsx",
    ],
  },
  {
    name: "issue-provider-detail",
    page: "/issue-provider-preview.html?view=detail",
    ready: ".issue-provider-row",
    size: { width: 960, height: 720 },
    open: async (page) => {
      await page.locator(".issue-provider-row").first().click()
      await page
        .getByRole("dialog", { name: "Verify the publishing checklist" })
        .waitFor()
      await page
        .locator(".issue-provider-discussion .issue-comment-text code")
        .first()
        .waitFor()
    },
    sources: [
      "src/desktop/issues/ui/provider-cards.tsx",
      "src/desktop/issues/ui/issue-texts.tsx",
    ],
  },
  {
    name: "issue-provider-discussion-empty",
    page: "/issue-provider-preview.html?view=quiet",
    ready: ".issue-provider-row",
    size: { width: 960, height: 720 },
    open: async (page) => {
      await page.locator(".issue-provider-row").first().click()
      await page
        .locator(".issue-provider-discussion > .issue-comment-text strong")
        .first()
        .waitFor()
    },
    sources: ["src/desktop/issues/ui/provider-cards.tsx"],
  },
  {
    name: "issue-provider-discussion-unavailable",
    page: "/issue-provider-preview.html?view=unavailable",
    ready: ".issue-provider-row",
    size: { width: 960, height: 720 },
    open: async (page) => {
      await page.locator(".issue-provider-row").first().click()
      await page.locator(".issue-provider-discussion button").first().waitFor()
    },
    sources: ["src/desktop/issues/ui/provider-cards.tsx"],
  },
  {
    name: "issue-provider-wrapped",
    page: "/issue-provider-preview.html?view=wrapped",
    ready: ".issue-provider-row",
    size: { width: 390, height: 720 },
    open: async (page) => {
      await openProviderReview(page)
      await page.getByRole("button", { name: "Revision: Revision 2" }).click()
      await page.getByRole("menuitemradio", { name: "Revision 1" }).click()
      await page.locator('[data-slot="change-diff-view"]').waitFor()
      await page.getByText("Ready for publication", { exact: false }).first().waitFor()
      for (const slot of ["focus-view-close", "focus-view-body", "changes-view-main"]) {
        const box = await page.locator('[data-slot="' + slot + '"]').boundingBox()
        if (!box || box.x < 0 || box.x + box.width > 390)
          throw new Error(slot + " outside the viewport")
      }
    },
    sources: ["src/desktop/issues/ui/provider-cards.tsx"],
  },
  {
    name: "issue-provider-reviews-unavailable",
    page: "/issue-provider-preview.html?view=unavailable",
    ready: ".issue-provider-row",
    size: { width: 1440, height: 840 },
    open: async (page) => {
      for (const mode of ["list", "board"]) {
        if (mode === "board")
          await page.getByText("Board", { exact: true }).first().click()
        const card = page
          .locator(
            `[data-showing=${mode}] ${mode === "board" ? ".issue-card" : ".issue-provider-row"}`,
          )
          .first()
        await card.click()
        await page.getByText("View reviews", { exact: true }).click()
        await page.getByText("No review details available.", { exact: true }).waitFor()
        await page.getByText("Reload to see your tasks", { exact: true }).waitFor()
        await page.getByText("Reload tasks", { exact: true }).click()
        await card.waitFor()
      }
      await page.locator(".issue-card").first().click()
      await page.getByText("View reviews", { exact: true }).click()
      await page.getByText("No review details available.", { exact: true }).waitFor()
    },
    sources: ["src/desktop/issues/ui/issues-view.tsx"],
  },
  {
    name: "issue-provider-reviews",
    page: "/issue-provider-preview.html?view=detail",
    ready: ".issue-provider-row",
    size: { width: 960, height: 720 },
    open: async (page) => {
      await openProviderReview(page)
      await page.getByText("Publish the release notes", { exact: true }).waitFor()
      await page.keyboard.press("Escape")
      await page.locator(".issue-provider-row").first().click()
      await page.getByText("View reviews", { exact: true }).waitFor()
      if (await page.getByText("Publish the release notes", { exact: true }).count())
        throw new Error("Review data survived dismissal")
      await page.getByText("View reviews", { exact: true }).click()
      await page.getByText("Publish the release notes", { exact: true }).waitFor()
      const revision = page.getByRole("button", { name: /^Revision:/ })
      await page.getByText("Checkout required for diff").waitFor()
      await page
        .getByText("Repository 3/docs/release/publishing-checklist.md", { exact: true })
        .waitFor()
      if (
        await page
          .locator(
            '[data-slot="focus-view-sidebar-toggle"],[data-slot="changes-view-toolbar"]',
          )
          .count()
      )
        throw new Error("Unavailable diffs reported empty review progress")
      await revision.click()
      await page.getByRole("menuitemradio", { name: "Revision 1" }).click()
      await page
        .locator(
          '[data-changes-view][data-changes-mode="diff"] [data-slot="changes-view-toolbar"]',
        )
        .waitFor()
      await page.locator('[data-slot="focus-view-sidebar-toggle"]').waitFor()
      await page
        .locator(".issue-provider-thread pre code")
        .getByText("echo sample")
        .waitFor()
      if (await page.locator(".issue-provider-thread :is(a,img,button)").count())
        throw new Error("Provider Markdown created an active element")
      const patch = page.locator('[data-slot="diff-file"]')
      await patch.getByText("Final release", { exact: false }).first().waitFor()
      if ((await patch.count()) !== 3) throw new Error("Expected three patches")
      const tree = await page
        .locator('[data-sidebar="shown"] [data-slot="focus-view-sidebar"]')
        .boundingBox()
      const diff = await patch.first().boundingBox()
      if (!tree || !tree.width || !diff || tree.x + tree.width > diff.x)
        throw new Error("Expected changed files to the left of the diff")
      for (const prefix of [
        "File 1/Snapshot 1/",
        "File 2/Repository 2/",
        "File 3/Repository 2/",
      ]) {
        await page
          .locator('[data-slot="diff-file"][data-path^="' + prefix + '"]')
          .waitFor()
      }
      await page.getByText("Split", { exact: true }).click()
      await patch.locator('[data-diff-type="split"]').first().waitFor()
      await page.getByText("Unified", { exact: true }).click()
      await page
        .locator(".issue-provider-thread strong")
        .getByText("release date")
        .waitFor()
      await page
        .locator(".issue-provider-thread code")
        .getByText("CHANGELOG.md")
        .waitFor()
      await patch.getByText("Ready for publication", { exact: false }).first().waitFor()
      await page.locator('[data-slot="diff-file-reviewed"]').first().click()
      await page
        .locator('[data-slot="changes-view-progress"]')
        .filter({ hasText: "1/3" })
        .waitFor()
      await revision.click()
      await page.getByRole("menuitemradio", { name: "Revision 2" }).click()
      await page.getByText("Checkout required for diff").waitFor()
      if ((await patch.count()) || (await page.locator(".issue-provider-thread").count()))
        throw new Error("Previous revision survived")
      await revision.click()
      await page.getByRole("menuitemradio", { name: "Revision 1" }).click()
      await page
        .locator('[data-slot="changes-view-progress"]')
        .filter({ hasText: "0/3" })
        .waitFor()
    },
    sources: [
      "src/desktop/ui/change-review.tsx",
      "src/desktop/issues/ui/provider-cards.tsx",
    ],
  },
  {
    name: "issue-provider-mirrored",
    page: "/issue-provider-preview.html?view=mirrored",
    ready: ".issues-list-row",
    size: { width: 1440, height: 840 },
    open: async (page) => {
      const rows = page.locator("[data-showing=list] .issues-list-row")
      await rows.nth(1).waitFor()
      if ((await rows.count()) !== 2) throw new Error("a saved provider task shows once")
      await page.getByText("Board", { exact: true }).first().click()
      await page.locator(".issue-card").nth(1).waitFor()
    },
    sources: [
      "src/desktop/issues/ui/issues-view.tsx",
      "src/desktop/issues/model/issue-copy.ts",
    ],
  },
  {
    name: "issue-provider-search",
    page: "/issue-provider-preview.html?view=search",
    ready: ".issue-provider-row",
    size: { width: 960, height: 720 },
    open: async (page) => {
      await page.getByLabel("Search tasks").fill("publishing")
      await page.getByText("No matches in loaded tasks", { exact: true }).waitFor()
      await page.getByText("Load next page", { exact: true }).click()
      await page.getByText("Verify the publishing checklist", { exact: true }).waitFor()
    },
    sources: ["src/desktop/issues/ui/issues-view.tsx"],
  },
  {
    name: "issue-provider-empty-page",
    page: "/issue-provider-preview.html?view=empty",
    ready: ".issues-view[data-phase=live]",
    size: { width: 960, height: 720 },
    open: async (page) => {
      await page.getByText("Load next page", { exact: true }).waitFor()
      if (await page.locator(".issues-tab .issues-count").count())
        throw new Error("A partial page cannot give totals")
      if (await page.getByText("No tasks yet", { exact: true }).count())
        throw new Error("A partial page cannot establish an empty project")
    },
    sources: ["src/desktop/issues/ui/issues-view.tsx"],
  },
  {
    name: "shared-project-tasks",
    page: `${sharesPreview.page}?view=project`,
    ready: sharesPreview.ready,
    size: { width: 1200, height: 800 },
    open: async (page) => {
      await page.locator(sharesPreview.tasks).click()
      await page.locator(sharesPreview.taskRow).first().waitFor()
    },
    sources: [
      ...sharedProjectSources,
      "src/desktop/issues/ui/issues-view.tsx",
      "src/desktop/issues/ui/issues-parts.tsx",
      "src/desktop/issues/ui/issues-list.",
      "src/desktop/issues/ui/issues-context.tsx",
      "src/desktop/issues/ui/issues.css",
    ],
  },
  {
    name: "shared-project-board",
    page: `${sharesPreview.page}?view=project`,
    ready: sharesPreview.ready,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.locator(sharesPreview.tasks).click()
      await page.locator(sharesPreview.taskRow).first().waitFor()
      await page
        .getByRole("button", { name: "Board", exact: true })
        .or(page.getByRole("radio", { name: "Board" }))
        .first()
        .click()
      await page.locator(".issue-card").first().waitFor()
    },
    sources: ["src/desktop/issues/ui/issues-board.tsx"],
  },
  {
    name: "shared-with-you-reached",
    page: `${sharesPreview.page}?view=list&reached=1&away=1`,
    ready: sharesPreview.ready,
    size: { width: 1200, height: 800 },
    sources: [
      `${SHARES}ui/shared-with-you.tsx`,
      `${SHARES}model/reached.ts`,
      `${SHARES}ui/shares-context.tsx`,
    ],
  },
  {
    name: "shared-project-reached",
    page: `${sharesPreview.page}?view=reached&reached=1`,
    ready: sharesPreview.ready,
    size: { width: 1200, height: 800 },
    sources: [`${SHARES}ui/shared-project.tsx`, `${SHARES}ui/shared-access.tsx`],
  },
  {
    name: "shared-project-reached-away",
    page: `${sharesPreview.page}?view=reached&reached=1&away=1`,
    ready: sharesPreview.ready,
    size: { width: 1200, height: 800 },
    sources: [
      `${SHARES}ui/shared-project.tsx`,
      `${SHARES}ui/shared-access.tsx`,
      `${SHARES}ui/shares.css`,
    ],
  },
  {
    name: "shared-project-reached-tasks",
    page: `${sharesPreview.page}?view=reached&reached=1`,
    ready: sharesPreview.ready,
    size: { width: 1200, height: 800 },
    open: async (page) => {
      await page.locator(sharesPreview.tasks).click()
      await page.locator(sharesPreview.taskRow).first().waitFor()
    },
    sources: [
      `${SHARES}ui/shared-project.tsx`,
      "src/desktop/issues/ui/issues-view.tsx",
      "src/desktop/issues/ui/issues-parts.tsx",
      "src/desktop/issues/ui/issues-list.tsx",
    ],
  },
  {
    name: "shared-issue-reached-away",
    page: `${sharesPreview.page}?view=issue&reached=1&away=1`,
    ready: "[data-shared-issue] .issue-detail",
    size: { width: 1200, height: 800 },
    sources: [
      `${SHARES}ui/shared-issue.tsx`,
      `${SHARES}ui/shared-access.tsx`,
      "src/desktop/ui/quiet-note.tsx",
      "src/desktop/ui/quiet-note.css",
      "src/desktop/issues/ui/issue-detail.tsx",
      "src/desktop/issues/ui/issue-card.tsx",
      "src/desktop/issues/ui/sections/question-entry.tsx",
      "src/desktop/issues/ui/threads.ts",
      "src/desktop/issues/ui/issue-page.tsx",
    ],
  },
  {
    name: "issues-all-tasks",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await page.keyboard.press(keys.settings)
      await page.locator(css.settingsCategory, { hasText: "Workspace" }).click()
      await page.getByRole("button", { name: "Layout", exact: true }).click()
      await page.getByRole("menuitemradio", { name: "Issues", exact: true }).click()
      await page.getByRole("button", { name: "Back to nessa Studio" }).first().click()
      await page.locator(css.settings).waitFor({ state: "detached" })
      await page.locator(".issues-side-nav button", { hasText: "Tasks" }).first().click()
      await page.getByRole("region", { name: "Tasks", exact: true }).waitFor()
    },
    sources: ["src/desktop/issues/ui/issues-all.tsx"],
  },
  {
    name: "issues-task-page",
    page: "/desktop.html",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: (page) => openTaskPage(page),
    sources: [
      "src/desktop/issues/ui/issue-texts.tsx",
      "src/desktop/issues/ui/issue-page.tsx",
      "src/desktop/issues/ui/issues-view.tsx",
      "src/desktop/issues/ui/issue-detail.tsx",
      "src/desktop/issues/ui/thread-picker.tsx",
    ],
  },
  {
    name: "speak-issue-comment",
    page: "/desktop.html?says=Ask them why the totals moved last week.",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openTaskPage(page)
      await speakBeside(page, ".issue-comment-actions")
    },
    sources: [
      "src/desktop/dictation/ui/",
      "src/dictation/ui/",
      "src/desktop/issues/ui/issue-detail.tsx",
    ],
  },
  {
    name: "speak-issue-answer",
    page: "/desktop.html?says=Play it once, then leave it off.",
    ready: css.workspace,
    size: { width: 1440, height: 900 },
    open: async (page) => {
      await openTaskPage(page, page.locator('[id^="issue-row-"]').nth(3))
      await page.getByRole("button", { name: "Write it" }).click()
      await speakBeside(page, "[data-answering]")
    },
    sources: [
      "src/desktop/dictation/ui/",
      "src/dictation/ui/",
      "src/desktop/issues/ui/issue-detail.tsx",
    ],
  },
  {
    name: "speak-github-comment",
    page: "/desktop.html?says=Can we ship this on Monday?",
    ready: '[aria-label="Show places"]',
    size: { width: 1200, height: 800 },
    open: async (page) => {
      await page.getByLabel("Show places").first().click()
      await page
        .getByRole("button", { name: /^Issues/ })
        .first()
        .click()
      await page.getByRole("button", { name: "Pull requests" }).click()
      await page
        .getByText(/^Give each running job/)
        .first()
        .click()
      await speakBeside(page, ".gh-act-composer")
    },
    sources: [
      "src/desktop/dictation/ui/",
      "src/dictation/ui/",
      "src/desktop/github-issues/ui/github-activity.tsx",
      "src/desktop/github-issues/ui/github-issues.css",
    ],
  },
]
