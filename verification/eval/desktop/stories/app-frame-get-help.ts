import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { appWorld } from "../apps.ts"
import { loadStudentWorkspacePackage } from "../mounted-app.ts"
import { sentPackage } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PLUGIN-003",
    scenario: "get-help-from-the-page",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "records.read",
    ],
    world: appWorld(),
  },
  async ({ people, abort }) => {
    const owner = await people.owner.app()
    const pkg = await loadStudentWorkspacePackage()
    const review = await owner.calls.plugins.review({
      transfer: await sentPackage(owner, pkg),
    })
    assert.deepEqual([...review.requestedCapabilities].sort(), [
      "artifacts.change",
      "chats.change",
      "issues.change",
    ])
    await owner.calls.plugins.install(
      { transfer: await sentPackage(owner, pkg), reviewedDigest: review.digest },
      { requestId: `eval-${randomUUID()}` },
    )
    await owner.calls.plugins.setPinned(
      { appId: "student-workspace", sidebar: true },
      { requestId: `eval-${randomUUID()}` },
    )
    const own = (await owner.calls.plugins.list()).apps.find(
      (app) => app.appId === "student-workspace",
    )?.setup?.projectId
    assert.ok(own, "setup made the app's own project")

    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened
    await page
      .locator(".sidebar-mounted-app")
      .filter({ hasText: "Student workspace" })
      .click()
    const app = page
      .frameLocator('iframe[data-mounted-app-frame="student-workspace"]')
      .frameLocator("iframe")
    await app
      .getByRole("button", { name: /Systems & Algorithms/ })
      .first()
      .click()
    await app.getByRole("heading", { name: "Systems & Algorithms" }).waitFor()
    await app.getByRole("button", { name: "Get help" }).click()
    await app.getByRole("status").filter({ hasText: "An agent is on it" }).waitFor()

    const listed = await waitFor(
      () => owner.calls.issues.list({ projectId: own }),
      (list) => list.issues.length === 1,
      abort,
      "the page's Get help opens one issue in the app's own project",
    )
    const [help] = listed.issues
    assert.deepEqual(
      help?.createdBy,
      { kind: "app", id: "student-workspace", person: owner.productSession.principalId },
      "PLUGIN-010: the issue names the app and the person",
    )
    assert.ok(help?.lead?.threadId, "the issue starts its agent lead")
    assert.deepEqual(opened.errors(), [])
  },
)
