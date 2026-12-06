import { randomUUID } from "node:crypto"
import { groupWithPeople, refusal } from "../lib/stress-groups.mjs"

export const plan = {
  knob: "usageSummaries",
  needs: ["modelProvider"],
  default: 1,
  what: "an organization admin reads usage.summary for a window of UTC days by organization, team and person: a team's new chat, new issue and closed issue appear on the team's row, on the row of the person who did each, and in the totals; every page's rows are in the answer once; each grouping's costs add up to the total, which is the sum of the usage ledger's rows (no rows, so zero, until team turns go through the egress); a member is refused, and so are a window over 366 days and an unknown team",
  after: 354,
}

const DAY_MS = 86_400_000
const day = (at) => new Date(at).toISOString().slice(0, 10)
const keyOf = (row) => `${row.subject.kind}:${row.subject.id ?? ""}`

async function everyRow(admin, params, failures) {
  const rows = []
  let cursor
  let first
  do {
    const page = await admin.usage.summary({ ...params, ...(cursor ? { cursor } : {}) })
    first ??= page
    rows.push(...page.rows)
    cursor = page.next
  } while (cursor)
  if (new Set(rows.map(keyOf)).size !== rows.length)
    failures.push(`usage.summary by ${params.by} answered a subject twice`)
  return { ...first, rows }
}

async function ledgerCost(admin, fromMs, toMs) {
  let cost = 0
  let cursor
  do {
    const page = await admin.budgets.usage({ sinceMs: fromMs, limit: 500, cursor })
    for (const row of page.rows) if (row.admittedAtMs < toMs) cost += row.costMicros
    cursor = page.cursor
  } while (cursor)
  return cost
}

export default async function usageSummaryStep(run, step, failures) {
  const group = await groupWithPeople(run, step, "usage")
  try {
    const { admin } = group
    const [first, second] = group.people
    const now = Date.now()
    const window = { from: day(now - DAY_MS), to: day(now + 2 * DAY_MS) }
    const fromMs = Date.parse(`${window.from}T00:00:00Z`)
    const toMs = Date.parse(`${window.to}T00:00:00Z`)
    const before = await admin.usage.summary({ ...window, by: "organization" })

    const channel = await group.channel(first, "usage")
    await first.client.conversation.create({
      conversationId: randomUUID(),
      agent: run.stack.agent,
      channelId: channel.channelId,
    })
    const created = await first.client.issues.create({
      projectId: channel.channelId,
      title: `usage ${step.index ?? 0}`,
      owner: group.owner,
    })
    const issue = created.issue ?? created
    await second.client.issues.setStatus({
      owner: group.owner,
      issue: issue.issueId,
      version: issue.version,
      action: "close",
    })

    const organization = await everyRow(
      admin,
      { ...window, by: "organization" },
      failures,
    )
    if (
      organization.rows.length !== 1 ||
      organization.rows[0].subject.kind !== "organization"
    )
      failures.push(
        "usage.summary by organization does not answer the one organization row",
      )
    for (const [field, least] of [
      ["chatsCreated", 1],
      ["issuesCreated", 1],
      ["issuesClosed", 1],
    ])
      if (organization.total[field] < before.total[field] + least)
        failures.push(
          `the organization's ${field} went from ${before.total[field]} to ${organization.total[field]} after ${least} more`,
        )
    if (organization.from !== window.from || organization.to !== window.to)
      failures.push("usage.summary does not echo the window it was asked for")

    const teams = await everyRow(admin, { ...window, by: "team" }, failures)
    const ours = teams.rows.find((row) => row.subject.id === group.groupId)
    if (!ours) failures.push("usage.summary by team leaves out the team that worked")
    else {
      if (ours.chatsCreated < 1) failures.push("the team's row counts no new chat")
      if (ours.issuesCreated !== 1 || ours.issuesClosed !== 1)
        failures.push(
          `the team's row counts ${ours.issuesCreated} issues opened and ${ours.issuesClosed} closed, not 1 and 1`,
        )
    }

    const people = await everyRow(admin, { ...window, by: "person" }, failures)
    const opener = people.rows.find((row) => row.subject.id === first.principalId)
    const closer = people.rows.find((row) => row.subject.id === second.principalId)
    if (!opener || opener.chatsCreated < 1 || opener.issuesCreated !== 1)
      failures.push("the person who made the chat and the issue has no row counting both")
    if (!closer || closer.issuesClosed !== 1 || closer.issuesCreated !== 0)
      failures.push("the person who closed the issue has no row counting only that")

    const within = await everyRow(
      admin,
      { ...window, by: "person", teamId: group.groupId },
      failures,
    )
    if (within.total.subject.kind !== "team" || within.total.subject.id !== group.groupId)
      failures.push("a summary within a team does not total that team")
    if (within.total.issuesCreated !== 1 || within.total.issuesClosed !== 1)
      failures.push(
        "a summary within the team does not total its one issue opened and closed",
      )
    const strangers = within.rows.filter(
      (row) => ![first.principalId, second.principalId].includes(row.subject.id),
    )
    if (strangers.length)
      failures.push(
        `a summary within the team names ${strangers.length} people outside it`,
      )

    for (const grouped of [teams, people, within]) {
      const sum = grouped.rows.reduce((cost, row) => cost + row.costMicros, 0)
      if (sum !== grouped.total.costMicros)
        failures.push(
          `the rows of one grouping cost ${sum} together, not the total ${grouped.total.costMicros}`,
        )
    }
    let matched = false
    for (let attempt = 0; attempt < 5 && !matched; attempt += 1) {
      const total = (await admin.usage.summary({ ...window, by: "organization" })).total
      const ledger = await ledgerCost(admin, fromMs, toMs)
      const again = (await admin.usage.summary({ ...window, by: "organization" })).total
      matched = total.costMicros === ledger && again.costMicros === ledger
    }
    if (!matched)
      failures.push("the organization's cost never matched the usage ledger's rows")

    const member = await refusal(first.client.usage.summary({ ...window, by: "team" }))
    if (member !== "forbidden")
      failures.push(`a member reading usage.summary answered ${member}, not forbidden`)
    const long = await refusal(
      admin.usage.summary({ from: "2025-01-01", to: "2026-01-03", by: "team" }),
    )
    if (long !== "usage_window_too_long")
      failures.push(`a 367 day window answered ${long}`)
    const unknown = await refusal(
      admin.usage.summary({ ...window, by: "person", teamId: `grp-${randomUUID()}` }),
    )
    if (unknown !== "budget_subject_not_found")
      failures.push(`a summary within an unknown team answered ${unknown}`)
    const { groups } = await admin.groups.list()
    const root = groups.find((each) => !each.parentId)
    const rooted = root
      ? await refusal(admin.usage.summary({ ...window, by: "person", teamId: root.id }))
      : "no root group"
    if (rooted !== "budget_subject_not_found")
      failures.push(`a summary within the root group answered ${rooted}`)
    if (root && teams.rows.some((row) => row.subject.id === root.id))
      failures.push("the root group has a team row")
  } finally {
    await group.close()
  }
}
