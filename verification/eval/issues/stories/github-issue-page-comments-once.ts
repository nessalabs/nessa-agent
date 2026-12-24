import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import { FAKE_REPO, withFakeGithub } from "../fake-github.ts"
import { secondProject } from "../projects.ts"
import { GATEWAY_ONLY, agentWorld } from "../world.ts"
import { openSlot } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROVIDER-027",
    scenario: "github-issue-page-comments-once",
    needs: GATEWAY_ONLY,
    world: agentWorld(),
  },
  async ({ world, people, abort }) => {
    await withFakeGithub(world, people, abort, async (github) => {
      await asOwner(people, async (client) => {
        const projectId = await secondProject(client)
        await client.calls.issues.setSource({
          projectId,
          source: { kind: "github", repository: FAKE_REPO.fullName },
        })
        await waitFor(
          () => client.calls.issues.getSource({ projectId }),
          (source) => source.sync.lastOutcome === "complete",
          abort,
          "GitHub project sync to complete",
        )
        const listed = await client.calls.issues.list({ projectId })
        const issue = listed.issues.find(
          (each) => each.title === "Declare two gateways the same person",
        )
        assert.ok(issue, "the synced GitHub issue is listed")
        assert.equal(
          issue.mirrorOf?.reference,
          `${FAKE_REPO.fullName}#2`,
          "the mirror names its GitHub issue",
        )

        const shown = await openSlot(client, {
          issue: issue.issueId,
          slot: "issue.details",
        })
        assert.ok(
          shown.opened !== undefined,
          "the built-in GitHub provider's page is shown on a GitHub project's issue",
        )
        const reply = await client.calls.issues.callSlot({
          page: shown.opened.pageId,
          call: { tool: "provider_comment", body: "Seen from Nessa" },
        })
        assert.equal(reply.outcome, "applied")
        assert.deepEqual(
          github.commented(2),
          ["Seen from Nessa"],
          "the comment reaches GitHub once, on the page's own issue",
        )
      })
    })
  },
)
