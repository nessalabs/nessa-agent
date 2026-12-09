import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, person, story, waitFor } from "../../src/index.ts"
import { defaultModelOf, refusalCode } from "../group-turns.ts"

const EXPIRY_LEAD_MS = 4_000
const EXPIRY_WAIT_MS = 15_000

export default story(
  {
    rule: "SHARE-009",
    scenario: "issue-and-project-shares",
    needs: ["world.local", "people.many", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: {
        owner: person({ role: "owner" }),
        sharer: person(),
        reader: person(),
      },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    const sharer = await people.sharer.client()
    const reader = await people.reader.client()
    const board = { kind: "person" as const, id: people.sharer.principalId }
    const tag = randomUUID()
    const reqId = (name: string) => `${tag}-${name}`
    const model = await defaultModelOf(sharer, agents.codex)

    const project = await sharer.channels.create({
      requestId: reqId("project"),
      name: `issue-share-${seed}`,
      agent: agents.codex.kind,
      model,
      coordinator: false,
    })
    const projectId = project.channelId
    const made = await sharer.issues.create({
      projectId,
      title: `Shared issue ${seed}`,
    })
    const issue = made.issueId
    const resource = { kind: "issue" as const, id: issue }
    const readerSubject = { kind: "person" as const, id: people.reader.principalId }
    const reads = () => refusalCode(reader.issues.read(issue, { owner: board }))
    const comments = (body: string) =>
      refusalCode(reader.issues.comment({ owner: board, issue, body }))

    assert.equal(
      await reads(),
      "issue_not_permitted",
      "an unshared issue is refused to someone outside its owner",
    )

    const granted = await sharer.shares.grant({
      requestId: reqId("read"),
      resource,
      subject: readerSubject,
      access: "read",
    })
    assert.equal(granted.applied, true, "sharing an issue is applied")

    const received = await reader.shares.received()
    const found = received.shares.find((each) => each.resource.id === issue)
    assert.deepEqual(found?.owner, board, "share.received names the issue's owning board")

    assert.equal(await reads(), "allowed", "reading an issue shared to read succeeds")
    assert.equal(
      await comments("a reader may not comment"),
      "issue_not_permitted",
      "a person with a read share cannot comment on the issue",
    )

    const edited = await refusalCode(
      reader.issues.setStatus({
        owner: board,
        issue,
        version: made.version,
        action: "close",
      }),
    )
    assert.equal(
      edited,
      "issue_not_permitted",
      "closing an issue shared to read is refused issue_not_permitted",
    )

    const wholeBoard = await refusalCode(reader.issues.list({ owner: board }))
    assert.equal(
      wholeBoard,
      "issue_not_permitted",
      "listing the board of a single shared issue is refused",
    )

    const projectList = await refusalCode(reader.issues.list({ owner: board, projectId }))
    assert.equal(
      projectList,
      "issue_not_permitted",
      "listing a project when only one issue is shared is refused",
    )

    const reshared = await refusalCode(
      reader.shares.grant({
        requestId: reqId("reshare"),
        resource,
        subject: { kind: "person", id: people.sharer.principalId },
        access: "read",
      }),
    )
    assert.equal(
      reshared,
      "share_not_found",
      "sharing someone else's issue is refused share_not_found",
    )

    const own = await refusalCode(
      sharer.shares.grant({
        requestId: reqId("self"),
        resource,
        subject: { kind: "person", id: people.sharer.principalId },
        access: "read",
      }),
    )
    assert.equal(
      own,
      "share_not_found",
      "sharing an issue with its own owner is refused share_not_found",
    )

    await sharer.shares.grant({
      requestId: reqId("comment"),
      resource,
      subject: readerSubject,
      access: "comment",
    })
    const body = `comment through a share ${tag}`
    assert.equal(await comments(body), "allowed", "commenting with a comment share lands")
    const timeline = await sharer.issues.read(issue)
    assert.ok(
      timeline.entries.some(
        (entry) =>
          entry.kind === "comment" && entry.author?.id === people.reader.principalId,
      ),
      "the owner reads the comment made through a share",
    )

    await sharer.shares.revoke({
      requestId: reqId("stop"),
      resource,
      subject: readerSubject,
    })
    assert.notEqual(
      await reads(),
      "allowed",
      "a stopped issue share no longer reads the issue",
    )

    const projectShare = { kind: "channel" as const, id: projectId }
    const endsAtMs = world.clock.wallNow() + EXPIRY_LEAD_MS
    await sharer.shares.grant({
      requestId: reqId("project-read"),
      resource: projectShare,
      subject: readerSubject,
      access: "read",
      endsAtMs,
    })

    const listedIssues = await reader.issues.list({ owner: board, projectId })
    assert.ok(
      listedIssues.issues.some((card) => card.issueId === issue),
      "listing a shared project's issues includes the issue",
    )
    assert.equal(
      await reads(),
      "allowed",
      "a project share reaches the issues on its board",
    )

    await waitFor(
      reads,
      (status) => status !== "allowed",
      AbortSignal.any([abort, AbortSignal.timeout(EXPIRY_WAIT_MS)]),
      "the project share to stop reading its issues after its end time passes",
    )

    await sharer.shares.revoke({
      requestId: reqId("project-stop"),
      resource: projectShare,
      subject: readerSubject,
    })
  },
)
