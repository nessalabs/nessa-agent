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

    const project = (
      await sharer.projects.create(
        {
          name: `issue-share-${seed}`,
          agent: agents.codex.kind,
          model,
          coordinator: false,
        },
        { requestId: reqId("project") },
      )
    ).project
    const projectId = project.projectId
    const made = (
      await sharer.issues.create({ projectId, title: `Shared issue ${seed}` })
    ).issue
    const issue = made.issueId
    const resource = { kind: "issue" as const, id: issue }
    const readerSubject = { kind: "person" as const, id: people.reader.principalId }
    const reads = () => refusalCode(reader.issues.get({ issueId: issue, owner: board }))
    const comments = (body: string) =>
      refusalCode(reader.issues.addComment({ owner: board, issueId: issue, body }))

    assert.equal(
      await reads(),
      "not_allowed",
      "an unshared issue is refused to someone outside its owner",
    )

    const granted = await sharer.sharing.setShare(
      { resource, subject: readerSubject, access: "read" },
      { requestId: reqId("read") },
    )
    assert.equal(granted.applied, true, "sharing an issue is applied")

    const received = await reader.sharing.listReceivedShares()
    const found = received.items.find((each) => each.resource.id === issue)
    assert.deepEqual(
      found?.owner,
      board,
      "shares.listReceived names the issue's owning board",
    )

    assert.equal(await reads(), "allowed", "reading an issue shared to read succeeds")
    assert.equal(
      await comments("a reader may not comment"),
      "not_allowed",
      "a person with a read share cannot comment on the issue",
    )

    const edited = await refusalCode(
      reader.issues
        .setStatus({
          owner: board,
          issueId: issue,
          ifRevision: made.revision,
          action: "close",
        })
        .then(({ issue }) => issue),
    )
    assert.equal(
      edited,
      "not_allowed",
      "closing an issue shared to read is refused not_allowed",
    )

    const wholeBoard = await refusalCode(reader.issues.list({ owner: board }))
    assert.equal(
      wholeBoard,
      "not_allowed",
      "listing the board of a single shared issue is refused",
    )

    const projectList = await refusalCode(reader.issues.list({ owner: board, projectId }))
    assert.equal(
      projectList,
      "not_allowed",
      "listing a project when only one issue is shared is refused",
    )

    const reshared = await refusalCode(
      reader.sharing.setShare(
        {
          resource,
          subject: { kind: "person", id: people.sharer.principalId },
          access: "read",
        },
        { requestId: reqId("reshare") },
      ),
    )
    assert.equal(
      reshared,
      "share_not_found",
      "sharing someone else's issue is refused share_not_found",
    )

    const own = await refusalCode(
      sharer.sharing.setShare(
        {
          resource,
          subject: { kind: "person", id: people.sharer.principalId },
          access: "read",
        },
        { requestId: reqId("self") },
      ),
    )
    assert.equal(
      own,
      "share_not_found",
      "sharing an issue with its own owner is refused share_not_found",
    )

    await sharer.sharing.setShare(
      { resource, subject: readerSubject, access: "comment" },
      { requestId: reqId("comment") },
    )
    const body = `comment through a share ${tag}`
    assert.equal(await comments(body), "allowed", "commenting with a comment share lands")
    const timeline = await sharer.issues.get({ issueId: issue })
    assert.ok(
      timeline.entries.some(
        (entry) =>
          entry.kind === "comment" && entry.author?.id === people.reader.principalId,
      ),
      "the owner reads the comment made through a share",
    )

    await sharer.sharing.revokeShare(
      { resource, subject: readerSubject },
      { requestId: reqId("stop") },
    )
    assert.notEqual(
      await reads(),
      "allowed",
      "a stopped issue share no longer reads the issue",
    )

    const projectShare = { kind: "project" as const, id: projectId }
    const endsAtMs = world.clock.wallNow() + EXPIRY_LEAD_MS
    await sharer.sharing.setShare(
      { resource: projectShare, subject: readerSubject, access: "read", endsAtMs },
      { requestId: reqId("project-read") },
    )

    const listedIssues = await reader.issues.list({ owner: board, projectId })
    assert.ok(
      listedIssues.items.some((card) => card.issueId === issue),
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

    await sharer.sharing.revokeShare(
      { resource: projectShare, subject: readerSubject },
      { requestId: reqId("project-stop") },
    )
  },
)
