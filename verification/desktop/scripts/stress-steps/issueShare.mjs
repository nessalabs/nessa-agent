import { randomUUID } from "node:crypto"
import { waitFor } from "../lib/gateway-stack.mjs"
import { groupWithPeople, refusal } from "../lib/stress-groups.mjs"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "issueShares",
  needs: ["modelProvider"],
  default: 1,
  what: "a person shares one issue, then its whole project: the person it is shared with finds the issue's board in share.received, reads it only while shared, comments only with a comment share, never edits it or reads the rest of the board, lists the project's issues through a project share until its end time passes, and loses each read when the share stops",
  after: 310,
}

/**
 * issueShare: the first person makes a project of their own with an issue
 * in it. The second person, outside that owner, is refused it. Shared with
 * them to read, share.received names the issue and the board it is on; they
 * read it there but may not comment, edit it, list the board or the project.
 * Shared to comment, their comment lands and the owner reads it. Stopped,
 * the read is refused again. Then the project is shared to read with an end
 * a few seconds out: they list its issues and read the issue until the end
 * passes.
 */
export default async function issueShareStep(run, step, failures) {
  const group = await groupWithPeople(run, step, "is")
  try {
    const [owner, reader] = group.people
    const board = { kind: "person", id: owner.principalId }
    const tag = randomUUID()
    const id = (name) => `${tag}-${name}`
    const model = (await readWithReviews(run.client, run.main.id)).runtime?.model
    const project = await owner.client.channels.create({
      requestId: id("project"),
      name: `stress issue share ${step.index} s${run.knobs.seed}`,
      agent: run.stack.agent,
      model,
      coordinator: false,
    })
    const projectId = project.channelId
    const made = await owner.client.issues.create({
      projectId,
      title: `Shared issue r${step.index} s${run.knobs.seed}`,
    })
    const issue = made.issueId
    const resource = { kind: "issue", id: issue }
    const person = { kind: "person", id: reader.principalId }
    const reads = () => refusal(reader.client.issues.read(issue, { owner: board }))
    const comments = (body) =>
      refusal(reader.client.issues.comment({ owner: board, issue, body }))

    if ((await reads()) !== "issue_not_permitted")
      failures.push("an issue nobody shared was read by someone outside its owner")

    const granted = await owner.client.shares.grant({
      requestId: id("read"),
      resource,
      subject: person,
      access: "read",
    })
    if (!granted.applied)
      failures.push(`sharing an issue answered ${JSON.stringify(granted)}`)
    const received = await reader.client.shares.received()
    const found = received.shares.find((each) => each.resource.id === issue)
    if (found?.owner?.kind !== "person" || found?.owner?.id !== owner.principalId)
      failures.push(
        `share.received names the issue's board as ${JSON.stringify(found?.owner)}`,
      )
    const read = await reads()
    if (read !== "allowed") failures.push(`reading an issue shared to read: ${read}`)
    if ((await comments("a reader may not comment")) !== "issue_not_permitted")
      failures.push("a person an issue was shared with to read commented on it")
    const edited = await refusal(
      reader.client.issues.setStatus({
        owner: board,
        issue,
        version: made.version,
        action: "close",
      }),
    )
    if (edited !== "issue_not_permitted")
      failures.push(`closing an issue shared to read: ${edited}, not issue_not_permitted`)
    const whole = await refusal(reader.client.issues.list({ owner: board }))
    if (whole !== "issue_not_permitted")
      failures.push(
        `listing the board of a shared issue: ${whole}, not issue_not_permitted`,
      )
    const listed = await refusal(reader.client.issues.list({ owner: board, projectId }))
    if (listed !== "issue_not_permitted")
      failures.push(`listing a project only one issue of was shared: ${listed}`)
    const reshared = await refusal(
      reader.client.shares.grant({
        requestId: id("reshare"),
        resource,
        subject: { kind: "person", id: owner.principalId },
        access: "read",
      }),
    )
    if (reshared !== "share_not_found")
      failures.push(`sharing someone else's issue: ${reshared}, not share_not_found`)
    const own = await refusal(
      owner.client.shares.grant({
        requestId: id("self"),
        resource,
        subject: { kind: "person", id: owner.principalId },
        access: "read",
      }),
    )
    if (own !== "share_not_found")
      failures.push(`sharing an issue with its own owner: ${own}, not share_not_found`)

    await owner.client.shares.grant({
      requestId: id("comment"),
      resource,
      subject: person,
      access: "comment",
    })
    const body = `comment through a share ${tag}`
    const commented = await comments(body)
    if (commented !== "allowed")
      failures.push(`commenting with a comment share: ${commented}`)
    const timeline = await owner.client.issues.read(issue)
    if (
      !timeline.entries.some(
        (entry) => entry.kind === "comment" && entry.author?.id === reader.principalId,
      )
    )
      failures.push("the owner does not read the comment made through a share")

    await owner.client.shares.revoke({ requestId: id("stop"), resource, subject: person })
    if ((await reads()) === "allowed")
      failures.push("a stopped issue share still reads it")

    const projectShare = { kind: "channel", id: projectId }
    const ends = Date.now() + 4_000
    await owner.client.shares.grant({
      requestId: id("project-read"),
      resource: projectShare,
      subject: person,
      access: "read",
      endsAtMs: ends,
    })
    const page = await refusal(
      reader.client.issues.list({ owner: board, projectId }).then((listed) => {
        if (!listed.issues.some((card) => card.issueId === issue))
          throw Object.assign(new Error("missing"), { code: "issue_missing" })
      }),
    )
    if (page !== "allowed") failures.push(`listing a shared project's issues: ${page}`)
    if ((await reads()) !== "allowed")
      failures.push("a project share does not reach the issues on its board")
    const ended = await waitFor(
      async () => Date.now() > ends && (await reads()) !== "allowed",
      15_000,
    )
    if (!ended) failures.push("a project share still reads its issues after its end time")
    await owner.client.shares.revoke({
      requestId: id("project-stop"),
      resource: projectShare,
      subject: person,
    })
  } finally {
    await group.close()
  }
}
