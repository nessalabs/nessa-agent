import assert from "node:assert/strict"
import { existsSync, mkdirSync, renameSync, rmdirSync } from "node:fs"
import { join } from "node:path"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  person,
  story,
  waitFor,
} from "../../src/index.ts"
import { deleteSelectedTeam, openTeams, selectTeam, teamsUi } from "../teams-window.ts"

export default story(
  {
    rule: "GROUP-009",
    scenario: "offline-issue-store-keeps-team",
    needs: [
      "world.hosted",
      "people.many",
      "people.window",
      "world.window.chromium",
      "agent.mock",
      "fault.kill",
    ],
    world: {
      gateway: gateway.hosted(),
      people: {
        owner: person({ role: "owner" }),
        ada: person({ role: "admin" }),
      },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, seed, abort }) => {
    assert.ok(world.gateway?.namespace, "the hosted world exposes its gateway namespace")
    const teamName = `offline-team-${seed}`
    const store = join(world.gateway.namespace, "conversations", "issues.sqlite3")
    const files = [store, `${store}-wal`, `${store}-shm`]
    let hidden = false

    const adminBefore = await people.ada.client()
    const listed = await adminBefore.organization.listGroups()
    const root = listed.items.find((each) => each.parentId === null)
    assert.ok(root, "the organization has a root group")
    const teamId = (
      await adminBefore.organization.createGroup({
        ifRevision: listed.revision,
        parentId: root.groupId,
        name: teamName,
      })
    ).groupId

    const window = await people.ada.window("chromium")
    const { page } = window
    try {
      try {
        await advancedMode(page, abort)
        await closeSettings(page, abort)

        await world.faults.kill("gateway", "SIGTERM")
        for (const file of files) {
          if (existsSync(file)) renameSync(file, `${file}.aside`)
        }
        mkdirSync(store)
        hidden = true
        await world.server.restart()
        await page.reload({ waitUntil: "domcontentloaded", timeout: 30_000 })

        await openTeams(page, abort)
        await selectTeam(page, teamName)
        await deleteSelectedTeam(page)

        const refusal = page.locator(teamsUi.refusal)
        await waitFor(
          async () => (await refusal.textContent()) ?? "",
          (text) => text.includes("Try again"),
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          "Settings > Groups to show a Try again refusal",
        )

        const during = await (await people.ada.client()).organization.listGroups()
        assert.ok(
          during.items.some((each) => each.groupId === teamId),
          "the team stays while the issue store did not open",
        )

        await closeSettings(page, abort)

        await world.faults.kill("gateway", "SIGTERM")
        if (existsSync(store)) rmdirSync(store)
        for (const file of files) {
          if (existsSync(`${file}.aside`)) renameSync(`${file}.aside`, file)
        }
        hidden = false
        await world.server.restart()
        await page.reload({ waitUntil: "domcontentloaded", timeout: 30_000 })

        await openTeams(page, abort)
        await selectTeam(page, teamName)
        await deleteSelectedTeam(page)

        const afterAdmin = await people.ada.client()
        await waitFor(
          async () =>
            !(await afterAdmin.organization.listGroups()).items.some(
              (each) => each.groupId === teamId,
            ),
          (gone) => gone,
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          "the empty team to be deleted once every store opens again",
        )
      } finally {
        if (hidden) {
          await world.faults.kill("gateway", "SIGTERM").catch(() => {})
          if (existsSync(store)) rmdirSync(store)
          for (const file of files) {
            if (existsSync(`${file}.aside`)) renameSync(`${file}.aside`, file)
          }
          await world.server.restart().catch(() => {})
        }
      }
    } finally {
      await window.close()
    }
  },
)
