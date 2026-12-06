import { startTenantCell, until } from "../lib/tenant-cell.mjs"

export const pair = { needs: [] }

const epochOf = (answer) => answer.headers["nessa-placement-epoch"]

export default async function orgRetireStep(_pair, step, failures) {
  const fail = (text) => failures.push(`orgRetire: ${text}`)
  let cell
  try {
    cell = await startTenantCell({ deployments: ["acme", "bolt"] })
    cell.put("acme", "serving", 2)
    cell.put("bolt", "serving", 3)
    for (const org of ["acme", "bolt"])
      if ((await cell.send(org, "/health")).status !== 200)
        return fail(`${org} did not start\n${cell.log()}`)
    const before = cell.gateways()

    if (cell.put("acme", "suspended", 4).status !== 0)
      return fail("acme was not suspended")
    if (!(await until(() => cell.gateways().length === 1, 60_000)))
      return fail(`a suspended organization's gateway kept running: ${cell.gateways()}`)
    const [left] = cell.gateways()
    if (!before.includes(left))
      return fail("suspending one organization restarted the other")
    const suspended = await cell.send("acme", "/health")
    if (suspended.status !== 421 || epochOf(suspended) !== "4")
      return fail(
        `a suspended organization was answered ${suspended.status} epoch ${epochOf(suspended)}`,
      )
    if ((await cell.send("bolt", "/health")).status !== 200)
      return fail("the other organization stopped answering")

    if (cell.put("acme", "serving", 4).status !== 0) return fail("acme was not resumed")
    if ((await cell.send("acme", "/health")).status !== 200)
      return fail(`a resumed organization did not start again\n${cell.log()}`)
    if ((await cell.login("acme", "acme")).status !== 204)
      return fail("a resumed organization lost its credentials")
    const resumed = cell.gateways()
    if (
      resumed.length !== 2 ||
      resumed.some((pid) => pid !== left && before.includes(pid))
    )
      return fail(
        `a resumed organization did not get a new process: ${before} then ${resumed}`,
      )

    if (cell.put("acme", "gone", 5).status !== 0) return fail("acme was not retired")
    if (!(await until(() => cell.gateways().length === 1, 60_000)))
      return fail("a retired organization's gateway kept running")
    const again = cell.put("acme", "serving", 6)
    if (again.status === 0 || !/terminal/.test(again.text))
      return fail(`a retired organization was served again: ${again.text}`)
    const retired = await cell.send("acme", "/health")
    if (retired.status !== 421 || epochOf(retired) !== "5")
      return fail(
        `a retired organization was answered ${retired.status} epoch ${epochOf(retired)}`,
      )
    if (cell.gateways().length !== 1 || cell.gateways()[0] !== left)
      return fail("retiring one organization disturbed the other's gateway")
    const rows = cell.rows()
    const { stopped, left: alive } = await cell.shutdown(90_000)
    if (!stopped) return fail("the cell did not stop on SIGTERM")
    if (alive.length) return fail(`gateway processes outlived the cell: ${alive}`)
    step.evidence = { rows }
  } catch (error) {
    fail(`${error.message}\n${cell?.log() ?? ""}`)
  } finally {
    await cell?.close().catch(() => {})
  }
}
