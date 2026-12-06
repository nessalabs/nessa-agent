import { execFileSync } from "node:child_process"
import { randomBytes, randomUUID } from "node:crypto"
import { setTimeout as sleep } from "node:timers/promises"

export const pair = { needs: [] }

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

const suffix = (deployment) => deployment.replaceAll("-", "_")

function scratchName(postgres) {
  const name = `scratch_${randomBytes(6).toString("hex")}`
  const url = new URL(postgres)
  url.pathname = `/${name}`
  return { name, url: url.href }
}

function fill(postgres, scratch, deployment) {
  sql(postgres, `CREATE DATABASE ${scratch.name}`)
  execFileSync(
    "bash",
    [
      "-c",
      'set -o pipefail; pg_dump --no-owner -n "$1" "$2" | sed "/^SET transaction_timeout = /d" | psql -v ON_ERROR_STOP=1 -q "$3" >/dev/null',
      "copy",
      `*_${suffix(deployment)}`,
      postgres,
      scratch.url,
    ],
    { stdio: "pipe", encoding: "utf8" },
  )
}

function restorations(postgres, deployment) {
  return sql(
    postgres,
    `SELECT fields->>'epoch' || ' ' || initiator FROM "a_${suffix(deployment)}".audit_events WHERE kind='deployment.restored' ORDER BY sequence`,
  )
    .split("\n")
    .filter(Boolean)
    .map((line) => {
      const [epoch, initiator] = line.split(" ")
      return { epoch: Number(epoch), initiator }
    })
}

function records(postgres, deployment) {
  return sql(
    postgres,
    `SELECT public_id || ':' || tail FROM "r_${suffix(deployment)}".es_names ORDER BY public_id`,
  )
}

async function readable(cell, replica, id) {
  const client = await cell.connect(replica)
  try {
    return await client.conversation.read(id).then(
      () => true,
      () => false,
    )
  } finally {
    client.close()
  }
}

async function create(cell, replica, agent) {
  const client = await cell.connect(replica)
  try {
    const id = randomUUID()
    await client.conversation.create({ conversationId: id, agent })
    return id
  } finally {
    client.close()
  }
}

export default async function hostedRestoreStep(pair, step, failures) {
  const fail = (text) => failures.push(`hostedRestore: ${text}`)
  const cell = pair.sibling()
  const scratch = scratchName(cell.postgres)
  try {
    const provisioned = cell.provision()
    if (provisioned.status !== 0) return fail(`provisioning failed: ${provisioned.text}`)
    const first = await cell.start()
    if (!(await until(leading(first), 60_000)))
      return fail(`the deployment never started:\n${first.describe()}`)
    const kept = await create(cell, first, pair.agent)
    const signedIn = await cell.signIn(first)
    if (signedIn !== 204 && signedIn !== 200)
      return fail(`a browser could not sign in before the restore point: ${signedIn}`)
    await first.stop()

    fill(cell.postgres, scratch, cell.deployment)

    const second = await cell.start()
    if (!(await until(leading(second), 60_000)))
      return fail(`the deployment did not start again:\n${second.describe()}`)
    const lost = await create(cell, second, pair.agent)
    await cell.signIn(second)
    if (!(await readable(cell, second, kept)) || !(await readable(cell, second, lost)))
      return fail("the chats made before the restore cannot be read")
    const adopt = (confirm) =>
      cell.command(
        "deployment",
        "adopt-restore",
        "--source-url",
        scratch.url,
        "--confirm",
        confirm,
      )
    const live = adopt(cell.deployment)
    if (live.status === 0 || !/another replica leads/.test(live.text))
      fail(`adopt-restore was not refused while a gateway leads: ${live.text}`)
    const before = second.epoch()
    const point = records(scratch.url, cell.deployment)
    const later = records(cell.postgres, cell.deployment)
    if (later === point || !later.includes(lost) || point.includes(lost))
      return fail("the deployment's records did not move past the restore point")
    await second.stop()
    await sleep(pair.ttlMs)

    const stranger = adopt(pair.deployment)
    if (stranger.status === 0 || !/another deployment/.test(stranger.text))
      fail(`adopt-restore did not refuse another deployment's id: ${stranger.text}`)

    const restored = adopt(cell.deployment)
    const at = Number(/was restored at epoch (\d+)/.exec(restored.text)?.[1])
    if (restored.status !== 0 || !(at > before))
      return fail(
        `adopt-restore failed or did not move above epoch ${before}: ${restored.text}`,
      )
    const ended = Number(/(\d+) browser sessions ended/.exec(restored.text)?.[1])
    if (ended !== 1)
      fail(
        `the restore ended ${ended} browser sessions, not the one the restore point held: ${restored.text}`,
      )
    const audited = restorations(cell.postgres, cell.deployment)
    if (
      audited.length !== 1 ||
      audited[0].epoch !== at ||
      !/^operator:.+/.test(audited[0].initiator ?? "")
    )
      fail(
        `the audit holds ${JSON.stringify(audited)}, not one restore at epoch ${at} with the operator who ran it`,
      )
    const fence = Number(
      sql(cell.postgres, `SELECT fence FROM "r_${suffix(cell.deployment)}".es_store`),
    )
    if (!(fence >= at))
      fail(`the record store's fence is ${fence}, below the restore's ${at}`)

    if (records(cell.postgres, cell.deployment) !== point)
      fail("the record store does not hold exactly what the restore point held")

    const third = await cell.start()
    if (!(await until(leading(third), 60_000)))
      return fail(`the restored deployment did not start:\n${third.describe()}`)
    if (!(third.epoch() > at))
      fail(`the restored deployment leads at epoch ${third.epoch()}, not above ${at}`)
    if (!(await readable(cell, third, kept)))
      fail("the chat made before the restore point is gone")
    step.evidence = {
      deployment: cell.deployment,
      epochs: [before, at, third.epoch()],
      audited,
      fence,
      streams: point.split("\n").length,
    }
  } catch (error) {
    fail(error.message)
  } finally {
    try {
      await cell.close()
    } finally {
      sql(cell.postgres, `DROP DATABASE IF EXISTS ${scratch.name} WITH (FORCE)`)
    }
  }
}
