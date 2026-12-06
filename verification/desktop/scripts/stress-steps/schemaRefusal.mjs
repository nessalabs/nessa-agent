import { execFileSync } from "node:child_process"
import { setTimeout as sleep } from "node:timers/promises"

export const pair = { needs: [] }

const OTHER_VERSION = 99

async function until(check, ms) {
  const end = Date.now() + ms
  do {
    if (await check()) return true
    await sleep(200)
  } while (Date.now() < end)
  return false
}

const leading = (replica) => async () =>
  replica.running() && replica.leads() && (await replica.healthy())

function sql(postgres, statement) {
  return execFileSync(
    "psql",
    [postgres, "-v", "ON_ERROR_STOP=1", "-qAt", "-c", statement],
    { stdio: "pipe", encoding: "utf8" },
  ).trim()
}

const schemaOf = (prefix, deployment) => `${prefix}_${deployment.replaceAll("-", "_")}`

function setVersion(postgres, deployment, version) {
  sql(
    postgres,
    `UPDATE "${schemaOf("d", deployment)}".nessa_schema_versions SET version=${version} WHERE component='deployment_lease'`,
  )
}

function recreations(postgres, deployment) {
  return sql(
    postgres,
    `SELECT fields->>'epoch' || ' ' || initiator FROM "${schemaOf("a", deployment)}".audit_events WHERE kind='deployment.recreated' ORDER BY sequence`,
  )
    .split("\n")
    .filter(Boolean)
    .map((line) => {
      const [epoch, initiator] = line.split(" ")
      return { epoch: Number(epoch), initiator }
    })
}

export default async function schemaRefusalStep(pair, step, failures) {
  const fail = (text) => failures.push(`schemaRefusal: ${text}`)
  const cell = pair.sibling()
  try {
    const provisioned = cell.provision()
    if (provisioned.status !== 0) return fail(`provisioning failed: ${provisioned.text}`)
    const first = await cell.start()
    if (!(await until(leading(first), 60_000)))
      return fail(`the deployment never started:\n${first.describe()}`)
    const started = first.epoch()
    const live = cell.command("deployment", "recreate", "--confirm", cell.deployment)
    if (live.status === 0 || !/still holds/.test(live.text))
      fail(`recreate was not refused while a gateway leads: ${live.text}`)
    await first.stop()
    const clean = cell.command("deployment", "check")
    if (clean.status !== 0) fail(`check failed on a matching schema: ${clean.text}`)

    setVersion(cell.postgres, cell.deployment, OTHER_VERSION)

    const refusedStart = await cell.start()
    const ended = await refusedStart.exited(60_000)
    if (!ended || refusedStart.child.exitCode === 0 || refusedStart.leads())
      fail(
        `a gateway started on a schema from another version:\n${refusedStart.describe()}`,
      )
    else if (!refusedStart.log().includes(`version ${OTHER_VERSION}`))
      fail(`the refusal does not name the version found:\n${refusedStart.describe()}`)
    await refusedStart.stop()

    const check = cell.command("deployment", "check")
    if (
      check.status === 0 ||
      !check.text.includes(`deployment_lease: version ${OTHER_VERSION}, this build needs`)
    )
      fail(`check did not report the other version: ${check.text}`)

    const stranger = cell.command("deployment", "recreate", "--confirm", pair.deployment)
    if (stranger.status === 0 || !/another deployment/.test(stranger.text))
      fail(`recreate did not refuse another deployment's id: ${stranger.text}`)
    const still = cell.command("deployment", "check")
    if (still.status === 0) fail("a refused recreate changed the schema")

    await sleep(pair.ttlMs)
    const recreated = cell.command("deployment", "recreate", "--confirm", cell.deployment)
    if (recreated.status !== 0) fail(`recreate failed: ${recreated.text}`)
    const after = cell.command("deployment", "check")
    if (after.status !== 0) fail(`check failed after recreate: ${after.text}`)
    const audited = recreations(cell.postgres, cell.deployment)
    if (
      audited.length !== 1 ||
      !(audited[0].epoch > started) ||
      !/^operator:.+/.test(audited[0].initiator ?? "")
    )
      fail(
        `the audit holds ${JSON.stringify(audited)}, not one recreate above epoch ${started} with the operator who ran it`,
      )

    const fresh = cell.provision()
    if (fresh.status !== 0)
      fail(`provisioning the recreated deployment failed: ${fresh.text}`)
    const again = await cell.start()
    if (!(await until(leading(again), 60_000)))
      fail(`the recreated deployment did not start:\n${again.describe()}`)
    else if (!(again.epoch() > started))
      fail(
        `the recreated deployment leads at epoch ${again.epoch()}, not above ${started}`,
      )
    step.evidence = {
      deployment: cell.deployment,
      refusedExit: refusedStart.child.exitCode,
      epochs: [started, again.epoch()],
      audited,
      check: check.text.trim().split("\n"),
    }
  } catch (error) {
    fail(error.message)
  } finally {
    await cell.close()
  }
}
