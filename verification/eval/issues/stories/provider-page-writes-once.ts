import assert from "node:assert/strict"
import type { PersonClient } from "../../src/api.ts"
import { story, waitFor } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import { type ScriptedProvider, withScriptedProvider } from "../scripted-provider.ts"
import { GATEWAY_ONLY, gatewayWorld } from "../world.ts"
import { openSlot } from "../../src/client-steps.ts"

const PAGE = "ui://scripted/issue-details"

async function open(client: PersonClient, issue: string) {
  const shown = await openSlot(client, { issue, slot: "issue.details" })
  assert.ok(shown.opened !== undefined, "the provider's page is shown on its issue")
  const input = JSON.parse(shown.opened.page.inputJson) as Record<string, unknown>
  return { pageId: shown.opened.pageId, page: shown.opened.page, input }
}

function comment(page: string, body: string) {
  return { page, call: { tool: "provider_comment" as const, body } }
}

function thumbsUp(page: string) {
  return {
    page,
    call: {
      tool: "provider_react" as const,
      target: { kind: "issue" as const },
      reaction: "+1",
      on: true,
    },
  }
}

async function synced(provider: ScriptedProvider, client: PersonClient) {
  await provider.sync(client)
  const [card] = await provider.board(client)
  assert.ok(card !== undefined)
  return card.issueId
}

export default story(
  {
    rule: "PROVIDER-027",
    scenario: "provider-page-writes-once",
    needs: GATEWAY_ONLY,
    world: gatewayWorld(),
  },
  async ({ world, people, abort }) => {
    await withScriptedProvider(
      world,
      people,
      {
        h1: {
          scope: "s1",
          item: "a#1",
          version: "v1",
          title: "Export stalls on Safari",
          state: "todo",
        },
      },
      ["s1"],
      async (provider) => {
        provider.offerPage("issue.details", PAGE, "<p>milestone alpha</p>")
        provider.bumpOnWrite()
        await asOwner(people, async (client) => {
          const issue = await synced(provider, client)

          const first = await open(client, issue)
          assert.equal(first.page.uri, PAGE)
          assert.equal(first.page.html, "<p>milestone alpha</p>")
          assert.deepEqual(
            [
              first.input.scope,
              first.input.handle,
              first.input.version,
              first.input.native,
            ],
            ["s1", "h1", "v1", { item: "a#1" }],
            "the page gets its own issue's current version and native extras",
          )

          assert.deepEqual(
            await client.calls.issues.callSlot(comment(first.pageId, "Seen on 17.4 too")),
            { outcome: "applied", comment: "C_1" },
          )
          assert.deepEqual(
            provider.posted(),
            [{ handle: "h1", body: "Seen on 17.4 too" }],
            "the comment reaches the provider once, on the page's own issue",
          )

          await assert.rejects(
            client.calls.issues.callSlot(thumbsUp(first.pageId)),
            /issue_stale/,
            "the comment moved the item, so the page's view is stale",
          )
          await assert.rejects(
            client.calls.issues.callSlot(thumbsUp(first.pageId)),
            /issue_stale/,
            "and a stale view keeps the page open rather than ending it",
          )

          assert.equal(await synced(provider, client), issue)
          await assert.rejects(
            client.calls.issues.callSlot(thumbsUp(first.pageId)),
            /issue_slot_closed/,
            "once the mirror follows, the issue's new version ends the old page",
          )

          const second = await open(client, issue)
          assert.equal(
            second.input.version,
            "v1.w",
            "the reopened page shows the new version",
          )
          assert.equal(
            (await client.calls.issues.callSlot(thumbsUp(second.pageId))).outcome,
            "applied",
          )
          assert.deepEqual(provider.reactions(), { "h1/issue/+1": true })

          const third = await open(client, await synced(provider, client))
          provider.delay("provider_visible", 1500)
          const visibleBefore = provider.calls("provider_visible")
          const closeOnceAsked = async () => {
            await waitFor(
              () => provider.calls("provider_visible"),
              (calls) => calls > visibleBefore,
              abort,
              "the provider to be asked if the issue is visible",
            )
            await client.calls.issues.closeSlot({ page: third.pageId })
          }
          await Promise.all([
            assert.rejects(
              client.calls.issues.callSlot(
                comment(third.pageId, "Sent from a closed page"),
              ),
              /issue_slot_closed/,
              "a call left waiting by a page that closed meanwhile is refused at dispatch",
            ),
            closeOnceAsked(),
          ])
          provider.delay("provider_visible", 0)
          assert.equal(
            provider.posted().length,
            1,
            "and nothing it asked reaches the provider",
          )

          const fourth = await open(client, issue)
          provider.loseNext("provider_react")
          assert.equal(
            (
              await client.calls.issues.callSlot({
                page: fourth.pageId,
                call: {
                  tool: "provider_react",
                  target: { kind: "issue" },
                  reaction: "eyes",
                  on: true,
                },
              })
            ).outcome,
            "unknown",
            "a lost reaction reply is unknown, and nothing is resent",
          )
          assert.equal(provider.sent("provider_react"), 2)

          const fifth = await open(client, await synced(provider, client))
          provider.revoke(["s1"])
          await assert.rejects(
            client.calls.issues.callSlot(comment(fifth.pageId, "After the revoke")),
            /issue_not_found/,
            "a revoked scope refuses the page's call",
          )
          await assert.rejects(
            client.calls.issues.callSlot(comment(fifth.pageId, "After the revoke")),
            /issue_slot_closed/,
            "and ends the page, so nothing revives it",
          )
          assert.equal(provider.sent("provider_comment"), 1)
        })
      },
    )
  },
)
