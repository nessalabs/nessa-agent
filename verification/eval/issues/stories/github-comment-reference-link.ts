import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, openTasks, ownerWindow, row } from "../window/issues-view.ts"

export default story(
  {
    rule: "IGH-004",
    scenario: "comment-reference-links-to-github",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    const title = "Comment references a GitHub issue"
    await asApp(people, async (client) => {
      const created = (await client.calls.issues.create({ projectId: "default", title }))
        .issue
      await client.calls.issues.addComment({
        issue: created.issueId,
        body: "Tracked in nessalabs/nessa-agent#1519 for follow-up.",
      })
    })

    const window = await ownerWindow(people)
    const page = window.page
    await openTasks(page)
    await row(page, title).waitFor({ timeout: 15_000 })
    await row(page, title).click()
    await page.locator(".issues-page .issue-detail").waitFor({ timeout: 10_000 })

    const link = page.locator(".issues-page .issue-comment-text a.issue-git-ref").first()
    await link.waitFor({ timeout: 10_000 })
    const seen = await link.evaluate((anchor) => {
      const style = getComputedStyle(anchor)
      const parent = anchor.parentElement
      return {
        text: anchor.textContent,
        href: anchor.getAttribute("href"),
        mark: anchor.querySelector("svg.issue-github-mark") !== null,
        background: style.backgroundColor,
        radius: style.borderTopLeftRadius,
        display: style.display,
        color: style.color,
        around: parent ? getComputedStyle(parent).color : "",
        oneLine: anchor.getClientRects().length === 1,
      }
    })
    assert.equal(seen.text, "nessalabs/nessa-agent#1519")
    assert.equal(seen.href, "https://github.com/nessalabs/nessa-agent/issues/1519")
    assert.equal(seen.mark, true, "reference has no GitHub mark")
    assert.equal(seen.oneLine, true, "GitHub mark and reference split across lines")
    assert.ok(
      seen.background === "rgba(0, 0, 0, 0)" || seen.background === "transparent",
      `reference has pill background ${seen.background}`,
    )
    assert.equal(seen.radius, "0px")
    assert.equal(seen.display, "inline")
    assert.equal(seen.color, seen.around, "reference is louder than surrounding text")
    assert.deepEqual(window.errors(), [])
  },
)
