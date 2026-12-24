import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, person, story, type PersonClient } from "../../src/index.ts"
import { withOpenAiProbe } from "../fake-model-probe.ts"
import { refusalCode, setupTeamWithMembers } from "../group-turns.ts"
import { newChat } from "../../src/client-steps.ts"

const DAY_MS = 86_400_000
const dayOf = (at: number) => new Date(at).toISOString().slice(0, 10)
const keyOf = (row: {
  readonly subject: { readonly kind: string; readonly id?: string }
}) => `${row.subject.kind}:${row.subject.id ?? ""}`

async function everyRow(
  admin: PersonClient,
  params: Parameters<PersonClient["account"]["getUsageSummary"]>[0],
) {
  const rows: Awaited<ReturnType<PersonClient["account"]["getUsageSummary"]>>["rows"] = []
  let cursor: string | undefined
  let first: Awaited<ReturnType<PersonClient["account"]["getUsageSummary"]>> | undefined
  do {
    const page = await admin.account.getUsageSummary({
      ...params,
      ...(cursor ? { after: cursor } : {}),
    })
    first ??= page
    rows.push(...page.rows)
    cursor = page.next ?? undefined
  } while (cursor)
  assert.ok(first, "usage.getSummary returned at least one page")
  assert.equal(
    new Set(rows.map(keyOf)).size,
    rows.length,
    `usage.getSummary by ${params.by} returns each subject at most once`,
  )
  return { ...first, rows }
}

async function ledgerCost(admin: PersonClient, fromMs: number, toMs: number) {
  let cost = 0
  let cursor: string | undefined
  do {
    const page = await admin.account.listUsageModelRequests({
      sinceMs: fromMs,
      limit: 500,
      after: cursor,
    })
    for (const row of page.items) {
      if (row.admittedAtMs < toMs) cost += row.costMicros
    }
    cursor = page.next ?? undefined
  } while (cursor)
  return cost
}

export default story(
  {
    rule: "USESUM-001",
    scenario: "rows-join-spend-and-work-by-subject",
    needs: ["world.local", "people.many", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: {
        owner: person({ role: "owner" }),
        first: person(),
        second: person(),
      },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed }) => {
    await withOpenAiProbe(world, async () => {
      const admin = await people.owner.client()
      const first = await people.first.client()
      const second = await people.second.client()
      const team = await setupTeamWithMembers({
        admin,
        members: [people.first, people.second],
        agent: agents.codex,
        name: "usage",
        seed,
      })

      const now = world.clock.wallNow()
      const range = { from: dayOf(now - DAY_MS), to: dayOf(now + 2 * DAY_MS) }
      const fromMs = Date.parse(`${range.from}T00:00:00Z`)
      const toMs = Date.parse(`${range.to}T00:00:00Z`)
      const before = await admin.account.getUsageSummary({
        ...range,
        by: "organization",
      })

      const channel = (
        await first.projects.create(
          {
            name: `usage-${seed}`,
            agent: agents.codex.kind,
            model: team.model,
            coordinator: false,
            owner: team.owner,
          },
          { requestId: `usage-ch-${seed}` },
        )
      ).project
      await newChat(first, {
        sessionId: randomUUID(),
        agent: agents.codex.kind,
        projectId: channel.projectId,
      })
      const created = (
        await first.issues.create({
          projectId: channel.projectId,
          title: `usage ${seed}`,
          owner: team.owner,
        })
      ).issue
      await second.issues.setStatus({
        owner: team.owner,
        issueId: created.issueId,
        ifRevision: created.revision,
        action: "close",
      })

      const organization = await everyRow(admin, { ...range, by: "organization" })
      assert.equal(organization.rows.length, 1)
      assert.equal(organization.rows[0]?.subject.kind, "organization")
      assert.ok(organization.total.sessionsCreated >= before.total.sessionsCreated + 1)
      assert.ok(organization.total.issuesCreated >= before.total.issuesCreated + 1)
      assert.ok(organization.total.issuesClosed >= before.total.issuesClosed + 1)
      assert.equal(organization.from, range.from)
      assert.equal(organization.to, range.to)

      const teams = await everyRow(admin, { ...range, by: "team" })
      const ours = teams.rows.find((row) => row.subject.id === team.groupId)
      assert.ok(ours, "usage.getSummary by team lists the team that worked")
      assert.ok(ours.sessionsCreated >= 1)
      assert.equal(ours.issuesCreated, 1)
      assert.equal(ours.issuesClosed, 1)

      const peopleSummary = await everyRow(admin, { ...range, by: "person" })
      const opener = peopleSummary.rows.find(
        (row) => row.subject.id === people.first.principalId,
      )
      const closer = peopleSummary.rows.find(
        (row) => row.subject.id === people.second.principalId,
      )
      assert.ok(
        opener && opener.sessionsCreated >= 1 && opener.issuesCreated === 1,
        "the person who made the chat and issue has a row counting both",
      )
      assert.ok(
        closer && closer.issuesClosed === 1 && closer.issuesCreated === 0,
        "the person who closed the issue has a row counting only that",
      )

      const within = await everyRow(admin, {
        ...range,
        by: "person",
        teamId: team.groupId,
      })
      assert.equal(within.total.subject.kind, "team")
      assert.equal(within.total.subject.id, team.groupId)
      assert.equal(within.total.issuesCreated, 1)
      assert.equal(within.total.issuesClosed, 1)
      const strangers = within.rows.filter(
        (row) =>
          row.subject.id !== people.first.principalId &&
          row.subject.id !== people.second.principalId,
      )
      assert.equal(strangers.length, 0, "team-scoped person summary names no outsiders")

      for (const grouped of [teams, peopleSummary, within]) {
        const sum = grouped.rows.reduce((cost, row) => cost + row.costMicros, 0)
        assert.equal(sum, grouped.total.costMicros)
      }

      const ledger = await ledgerCost(admin, fromMs, toMs)
      const latest = (
        await admin.account.getUsageSummary({ ...range, by: "organization" })
      ).total
      assert.equal(latest.costMicros, ledger)

      assert.equal(
        await refusalCode(first.account.getUsageSummary({ ...range, by: "team" })),
        "not_allowed",
        "a member reading usage.getSummary is refused forbidden",
      )
      assert.equal(
        await refusalCode(
          admin.account.getUsageSummary({
            from: "2025-01-01",
            to: "2026-01-03",
            by: "team",
          }),
        ),
        "usage_window_too_long",
        "a 367-day window is refused usage_window_too_long",
      )
      assert.equal(
        await refusalCode(
          admin.account.getUsageSummary({
            ...range,
            by: "person",
            teamId: `grp-${randomUUID()}`,
          }),
        ),
        "budget_subject_not_found",
        "an unknown team filter is refused budget_subject_not_found",
      )
      assert.equal(
        await refusalCode(
          admin.account.getUsageSummary({
            ...range,
            by: "person",
            teamId: team.rootId,
          }),
        ),
        "budget_subject_not_found",
        "the root group cannot be used as a team filter",
      )
      assert.ok(
        !teams.rows.some((row) => row.subject.id === team.rootId),
        "the root group has no team row",
      )
    })
  },
)
