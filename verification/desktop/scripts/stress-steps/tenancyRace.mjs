import { spawn } from "node:child_process"
import { randomBytes } from "node:crypto"
import { existsSync } from "node:fs"
import { join } from "node:path"
import { repoRoot } from "../lib/server.mjs"
import { judge } from "../lib/tenancy-race.mjs"

export const pair = { needs: [] }

const BIN = join(repoRoot, "target/debug/examples/tenancy_chaos")
const WRITERS = 4
const STEPS = 150
const KILL_AFTER = 20

function start(args, onLine = () => {}) {
  const child = spawn(BIN, args, { stdio: ["ignore", "pipe", "pipe"] })
  const lines = []
  let rest = ""
  let said = ""
  child.stdout.setEncoding("utf8")
  child.stdout.on("data", (chunk) => {
    const parts = (rest + chunk).split("\n")
    rest = parts.pop()
    for (const part of parts) {
      lines.push(JSON.parse(part))
      onLine(lines.length)
    }
  })
  child.stderr.setEncoding("utf8")
  child.stderr.on("data", (chunk) => {
    said += chunk
  })
  const timer = setTimeout(() => child.kill("SIGKILL"), 120_000)
  const done = new Promise((resolve) => {
    child.on("close", (code, signal) => {
      clearTimeout(timer)
      resolve({ code, signal, lines, said: said.slice(-400) })
    })
  })
  return { child, done }
}

async function once(args) {
  const { code, lines, said } = await start(args).done
  if (code !== 0) throw new Error(`tenancy_chaos ${args[0]} exited ${code}: ${said}`)
  return lines.at(-1)
}

export default async function tenancyRaceStep(pair, step, failures) {
  if (!existsSync(BIN)) {
    failures.push(
      "tenancyRace: the example is not built (cargo build -p nessa-postgres --example tenancy_chaos)",
    )
    return
  }
  const tag = randomBytes(5).toString("hex")
  const name = `race_${tag}`
  const cell = `race-${tag}`
  const deployments = [`acme-${tag}`, `beta-${tag}`]
  const evidence = {}
  try {
    const { url } = await once(["open", pair.postgres, name])
    await once(["read", url, cell, deployments[0]])
    for (const deployment of deployments) {
      let killed = 0
      const writers = Array.from({ length: WRITERS }, (_, writer) => {
        const run = start(
          [
            "write",
            url,
            cell,
            deployment,
            `org-${deployment}`,
            String(1 + writer + 7 * (step.index ?? 0)),
            String(STEPS),
          ],
          (count) => {
            if (writer === 0 && count === KILL_AFTER) {
              killed = 1
              run.child.kill("SIGKILL")
            }
          },
        )
        return run
      })
      const ended = await Promise.all(writers.map((each) => each.done))
      for (const [writer, end] of ended.entries())
        if (end.code !== 0 && !(writer === 0 && end.signal === "SIGKILL"))
          failures.push(
            `tenancyRace: writer ${writer} of ${deployment} exited ${end.code ?? end.signal}: ${end.said}`,
          )
      const attempts = ended.flatMap((end) => end.lines)
      const last = await once(["read", url, cell, deployment])
      for (const found of judge(attempts, last, killed))
        failures.push(`tenancyRace: ${deployment}: ${found}`)
      const count = (answer) => attempts.filter((each) => each.answer === answer).length
      if (!count("conflict"))
        failures.push(`tenancyRace: ${deployment}: no put lost a race`)
      evidence[deployment] = {
        committed: count("committed"),
        conflict: count("conflict"),
        refused: attempts.length - count("committed") - count("conflict"),
        killed,
        row: last,
      }
    }
    for (const deployment of deployments) await once(["schema", url, deployment])
    const tenants = await Promise.all(
      deployments.map((deployment, at) =>
        once(["tenant", url, deployment, deployments[1 - at], "40"]),
      ),
    )
    for (const [at, tenant] of tenants.entries()) {
      if (tenant.leaked || tenant.wrongUser)
        failures.push(
          `tenancyRace: ${deployments[at]} reached the other deployment: ${JSON.stringify(tenant)}`,
        )
      if (tenant.own !== 160 || tenant.denied !== 160 || tenant.rows !== 160)
        failures.push(
          `tenancyRace: ${deployments[at]} did not keep its own rows apart: ${JSON.stringify(tenant)}`,
        )
    }
    evidence.tenants = tenants
  } catch (error) {
    failures.push(`tenancyRace: ${error.message}`)
  } finally {
    await once(["close", pair.postgres, name, ...deployments]).catch((error) =>
      failures.push(`tenancyRace: cleanup: ${error.message}`),
    )
  }
  step.evidence = evidence
}
