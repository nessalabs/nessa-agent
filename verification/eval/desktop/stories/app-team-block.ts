import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { activity, appWorld, audited, connectApp, FULL, installPackage } from "../apps.ts"
import { refusal } from "../conversations.ts"
import { APPS_AUDIT, type AuditRecord } from "../records/audit.ts"
import { approveVersion, openedPackage } from "../../src/client-steps.ts"

const SOURCE = "apps.example.com"

export default story(
  {
    rule: "PLUGIN-006",
    scenario: "block-ends-live-app",
    needs: ["world.local", "agent.mock", "records.read"],
    world: appWorld(),
  },
  async ({ world, people }) => {
    const owner = await people.owner.client()
    const review = await installPackage(owner, "blocked-notes", (manifest) => ({
      ...manifest,
      requestedCapabilities: FULL,
      source: SOURCE,
    }))
    const listed = await activity(owner, "blocked-notes")
    assert.equal(listed?.source, SOURCE, "the registry lists the app's source")
    assert.equal(listed?.packageVersion, "1.0.0")
    assert.ok(listed?.digest, "the registry lists the app's digest")
    const reviewed = await openedPackage(
      owner,
      owner.calls.plugins.getPackage({ appId: "blocked-notes" }),
    )
    assert.ok(
      await approveVersion(owner, "blocked-notes", listed.digest, reviewed.package),
      "the team approves the installed version",
    )
    assert.deepEqual([...review.requestedCapabilities].sort(), [...FULL].sort())
    const issued = await owner.calls.plugins.issueCredential(
      { appId: "blocked-notes" },
      { requestId: randomUUID() },
    )
    const app = await connectApp(world, issued.credential)
    try {
      const block = randomUUID()
      assert.deepEqual(
        (
          await owner.calls.plugins.setSourceBlocked(
            { source: "example.com", blocked: true },
            { requestId: block },
          )
        ).ended,
        ["blocked-notes"],
        "blocking the domain ends the app whose source lies under it",
      )
      assert.equal(await activity(owner, "blocked-notes"), undefined)
      assert.notEqual(
        await refusal(app.calls.sessions.list()),
        "allowed",
        "the app's open session ends",
      )
      assert.notEqual(
        await refusal(
          connectApp(world, issued.credential).then((client) => client.close()),
        ),
        "allowed",
        "the credential signs in no more",
      )
      assert.ok(await audited(world, "blocked-notes", "app_uninstall", "uninstalled"))
      const records = (await world.records.read<AuditRecord>(APPS_AUDIT)).map(
        ({ value }) => value,
      )
      assert.ok(
        records.some(
          (value) =>
            value.kind === "app_uninstall" &&
            value.appId === "blocked-notes" &&
            value.cause === "source_blocked" &&
            value.blockedSource === "example.com",
        ),
        "the teardown names the block as its cause",
      )
      assert.ok(
        records.some(
          (value) => value.kind === "app_source_block" && value.phase === "blocked",
        ),
        "the block is recorded",
      )
      assert.equal(
        await refusal(
          installPackage(owner, "blocked-notes", (manifest) => ({
            ...manifest,
            source: SOURCE,
          })),
        ),
        "app_blocked",
        "a blocked app can't be installed again",
      )
      assert.deepEqual(
        (
          await owner.calls.plugins.setSourceBlocked(
            { source: "example.com", blocked: false },
            { requestId: randomUUID() },
          )
        ).ended,
        [],
        "lifting the block ends nothing",
      )
      await installPackage(owner, "blocked-notes", (manifest) => ({
        ...manifest,
        requestedCapabilities: FULL,
        source: SOURCE,
      }))
      assert.deepEqual(
        (
          await owner.calls.plugins.setSourceBlocked(
            { source: "example.com", blocked: true },
            { requestId: block },
          )
        ).ended,
        ["blocked-notes"],
        "the finished block asked again answers what it ended",
      )
      const again = await owner.calls.plugins.issueCredential(
        { appId: "blocked-notes" },
        { requestId: randomUUID() },
      )
      const back = await connectApp(world, again.credential)
      try {
        assert.equal(
          await refusal(back.calls.sessions.list()),
          "allowed",
          "a block asked again after it was lifted does not end the app",
        )
      } finally {
        back.close()
      }
    } finally {
      app.close()
    }
  },
)
