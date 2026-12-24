import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { appWorld } from "../apps.ts"
import { refusal } from "../conversations.ts"
import { saveStudySheetInWindow } from "../mounted-app.ts"
import { openLibrary } from "../pages/library.ts"
import { APPS_AUDIT, type AuditRecord } from "../records/audit.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PLUGIN-021",
    scenario: "one-app-every-sign-in",
    needs: ["world.local", "world.window.chromium", "world.window.host", "records.read"],
    world: appWorld(),
  },
  async (context) => {
    const terminal = await context.people.owner.client()
    const { owner, opened, sheet } = await saveStudySheetInWindow(context, terminal)
    assert.notEqual(
      terminal.productSession.principalId,
      owner.productSession.principalId,
      "the app was installed from another of the owner's sign-ins",
    )
    const read = await owner.calls.artifacts.get({
      conversationId: sheet.conversationId,
      artifactId: sheet.artifactId,
    })
    assert.equal(
      read.artifact.actor.kind === "person" && read.artifact.actor.person,
      owner.productSession.principalId,
      "PLUGIN-021: the app acts for the person whose window it is",
    )
    await openLibrary(opened.page)
    await opened.page.locator(`[data-library-card="${sheet.name}"]`).waitFor()

    const project = (await terminal.calls.plugins.list()).apps.find(
      (app) => app.appId === "student-workspace",
    )?.setup?.projectId
    assert.ok(project)
    await terminal.calls.plugins.uninstall(
      { appId: "student-workspace" },
      { requestId: randomUUID() },
    )
    assert.ok(
      !(await everyProject(owner)).channels.some((each) => each.channelId === project),
      "PLUGIN-021: uninstalled from the other sign-in, its project is gone",
    )
    assert.notEqual(
      await refusal(owner.calls.sessions.get({ conversationId: sheet.conversationId })),
      "allowed",
      "PLUGIN-021: and so is the chat that held the sheet",
    )
    const removals = (await context.world.records.read<AuditRecord>(APPS_AUDIT)).filter(
      ({ value }) => value.kind === "app_project" && value.phase === "removed",
    )
    assert.deepEqual(
      removals.map(
        ({ value }) => (value.initiator as { principalId?: string }).principalId,
      ),
      [terminal.productSession.principalId],
      "PLUGIN-021: the audit names the sign-in that asked",
    )
    assert.deepEqual(opened.errors(), [])
  },
)
