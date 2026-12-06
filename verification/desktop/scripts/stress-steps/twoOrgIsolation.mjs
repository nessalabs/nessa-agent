import { startTenantCell, until } from "../lib/tenant-cell.mjs"

export const pair = { needs: [] }

const ORGS = ["acme", "bolt"]

export default async function twoOrgIsolationStep(_pair, step, failures) {
  const fail = (text) => failures.push(`twoOrgIsolation: ${text}`)
  let cell
  try {
    cell = await startTenantCell({ deployments: ORGS })
    for (const [index, org] of ORGS.entries()) {
      const written = cell.put(org, "serving", index + 2)
      if (written.status !== 0)
        return fail(`the row of ${org} was not written: ${written.text}`)
    }
    if (cell.gateways().length !== 0)
      return fail("a gateway process ran before any request asked for its organization")
    const owner = {}
    for (const org of ORGS) {
      const health = await cell.send(org, "/health")
      if (health.status !== 200)
        return fail(`${org} answered /health with ${health.status}\n${cell.log()}`)
      owner[org] = cell.gateways().find((pid) => !Object.values(owner).includes(pid))
    }
    const started = cell.gateways()
    if (started.length !== 2)
      return fail(`${started.length} gateway processes serve two organizations`)

    const answers = {}
    for (const at of ORGS)
      for (const holder of ORGS)
        answers[`${holder}@${at}`] = (await cell.login(at, holder)).status
    for (const org of ORGS)
      if (answers[`${org}@${org}`] !== 204)
        return fail(
          `${org}'s own credential was answered ${answers[`${org}@${org}`]} at its host`,
        )
    if (answers["acme@bolt"] !== 401 || answers["bolt@acme"] !== 401)
      return fail(
        `a credential of one organization was not refused at the other: ${JSON.stringify(answers)}`,
      )

    const unknown = await cell.send("core", "/")
    if (unknown.status !== 421 || unknown.headers["nessa-placement-epoch"] !== "1")
      return fail(`a host the cell does not serve was answered ${unknown.status}`)

    const victim = owner.acme
    process.kill(victim, "SIGKILL")
    const other = await cell.send("bolt", "/health")
    if (other.status !== 200)
      return fail(
        `killing one gateway disturbed the other: bolt answered ${other.status}`,
      )
    const back = await until(
      () =>
        cell.send("acme", "/health").then(
          (answer) => answer.status === 200,
          () => false,
        ),
      60_000,
    )
    if (!back) return fail(`the killed organization did not come back\n${cell.log()}`)
    const replaced = await until(() => {
      const now = cell.gateways()
      return now.length === 2 && !now.includes(victim)
    }, 30_000)
    if (!replaced)
      return fail(
        `the killed gateway was not replaced by one process: ${cell.gateways()}`,
      )
    if (!cell.gateways().includes(owner.bolt))
      return fail("the other organization's gateway did not keep running")

    cell.stop()
    if (!(await cell.stopped(90_000))) return fail("the cell did not stop on SIGTERM")
    const left = started.concat(cell.gateways()).filter((pid) => {
      try {
        process.kill(pid, 0)
        return true
      } catch {
        return false
      }
    })
    if (left.length) return fail(`gateway processes outlived the cell: ${left}`)
    step.evidence = { logins: answers, gateways: started.length }
  } catch (error) {
    fail(`${error.message}\n${cell?.log() ?? ""}`)
  } finally {
    await cell?.close().catch(() => {})
  }
}
