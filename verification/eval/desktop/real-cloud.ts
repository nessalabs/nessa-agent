import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { readdirSync, readFileSync, writeFileSync } from "node:fs"
import { join, relative } from "node:path"
import { fileURLToPath } from "node:url"
import type { CheckContext, PersonClient } from "../src/api.ts"
import { chaos, gateway, mock, systemProcesses, waitFor } from "../src/index.ts"
import { lateStops, withWorld } from "../src/story.ts"
import { realTimer } from "../src/time.ts"
import { startWorld } from "../src/world.ts"

const MINUTE = 60_000
const LOOK_AGAIN_MS = 1_000
const TRIES_BEFORE_DEAD = 20
const SHOWN = [
  "id",
  "state",
  "error",
  "ttlSeconds",
  "createdAt",
  "stoppedAt",
  "setupStatus",
  "setupError",
  "wipePendingUntilRestart",
]

type CloudMachine = { readonly id: string } & Readonly<Record<string, unknown>>
export type Cloud = {
  machines(): Promise<readonly CloudMachine[]>
  delete(id: string): Promise<void>
}

const timer = realTimer()
const started = timer.now()
const said: string[] = []
export const say = (line: string) => {
  said.push(`${Math.round((timer.now() - started) / 1000)}s  ${line}\n`)
  process.stdout.write(said.at(-1) ?? "")
}
export const outliveTheTerminal = () => {
  for (const stream of [process.stdout, process.stderr])
    stream.on("error", () => undefined)
}

export const within = (abort: AbortSignal, minutes: number) =>
  AbortSignal.any([abort, AbortSignal.timeout(minutes * MINUTE)])

export async function signInToBoat(client: PersonClient, abort: AbortSignal) {
  const { signIn } = await client.machines.signInBoat()
  assert.ok(signIn?.url, "Boat gave no page to sign in on")
  systemProcesses().run(
    process.platform === "darwin" ? "open" : "xdg-open",
    [signIn.url],
    { PATH: process.env.PATH ?? "", HOME: process.env.HOME ?? "" },
    `eval-boat-sign-in-${process.pid}`,
  )
  say("waiting for the sign-in to Boat in the browser")
  const status = await waitFor(
    () => client.machines.getBoatStatus(),
    (now) => now.state === "connected" || now.signIn?.state === "failed",
    within(abort, 11),
    "the sign-in to Boat",
  )
  assert.equal(status.state, "connected", `the sign-in failed: ${status.signIn?.cause}`)
  say("signed in to Boat")
}

export function boatItself(): Cloud {
  const boat = async (...args: string[]) => {
    const ran = await systemProcesses().runUntil(
      {
        command: "boat",
        args: [...args, "--json", "--no-update"],
        env: { PATH: process.env.PATH ?? "", HOME: process.env.HOME ?? "" },
        tag: `eval-boat-${process.pid}`,
      },
      AbortSignal.timeout(MINUTE),
    )
    if (ran.status !== 0) throw new Error(`boat ${args[0]} failed: ${ran.stderr}`)
    return ran.stdout
  }
  return {
    machines: async () => {
      const listed = JSON.parse(await boat("list", "--all")) as {
        readonly pageInfo: { readonly hasMore: boolean }
        readonly sandboxes: readonly CloudMachine[]
      }
      assert.equal(listed.pageInfo.hasMore, false, "Boat did not list every machine")
      return listed.sandboxes
    },
    delete: async (id) => {
      assert.match(id, /^bx_[a-z0-9]+$/)
      await boat("delete", id, "--yes")
    },
  }
}

export function checkTestBoxes(path: string) {
  const { release, machineStopsAfterSeconds } = JSON.parse(
    readFileSync(path, "utf8"),
  ) as {
    readonly release: { readonly bundleUrl: string; readonly bundleSha256: string }
    readonly machineStopsAfterSeconds: number
  }
  assert.ok(
    machineStopsAfterSeconds > 0 && machineStopsAfterSeconds <= 3_600,
    "a machine may run an hour at most",
  )
  const sha256 = createHash("sha256")
    .update(readFileSync(fileURLToPath(release.bundleUrl)))
    .digest("hex")
  assert.equal(sha256, release.bundleSha256, "the test build is not the one named")
}

export const inOneWorld = (body: (context: CheckContext) => Promise<void>) =>
  withWorld({
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    shape: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
    chaos: chaos.quiet(),
    seed: 1,
    start: startWorld,
    late: lateStops(),
    body,
  })

export async function checkReadsTestBoxes() {
  const { result } = await inOneWorld(({ world }) =>
    world.server.restart({ env: { NESSA_TEST_BOXES: "/there-is-no-such-file" } }),
  )
  assert.match(
    JSON.stringify(result),
    /NESSA_TEST_BOXES can't be read/,
    "this server ignores NESSA_TEST_BOXES: build it again",
  )
}

export const told = (error: unknown): undefined => {
  say(`trying again: ${String(error)}`)
}

export async function machinesOfThisRun(client: PersonClient, cloud: Cloud) {
  const before = new Set((await cloud.machines()).map(({ id }) => id))
  const mine = new Set<string>()
  const boxes = async () => {
    const listed = (await client.machines.listBoxes()).items
    for (const { boxId, machine, extraMachines } of listed)
      for (const id of [boxId, machine, ...extraMachines])
        if (id !== undefined) mine.add(id)
    return listed
  }
  const inTheCloud = async () => {
    const added = (await cloud.machines()).filter(({ id }) => !before.has(id))
    const isMine = (machine: CloudMachine) =>
      [...mine].some((id) => JSON.stringify(machine).includes(id))
    return {
      ours: added.filter(isMine).map(({ id }) => id),
      others: added.filter((machine) => !isMine(machine)).map(({ id }) => id),
    }
  }
  const areInThisAccount = (abort: AbortSignal) =>
    waitFor(
      async () => {
        const listed = await boxes()
        const known = listed.some(({ machine }) => machine !== undefined)
        await timer.sleep(LOOK_AGAIN_MS)
        return known && (await inTheCloud()).ours.length === 1
      },
      (found) => found,
      within(abort, 5),
      "the new machine to be listed by the account `boat` is signed in to",
    )
  const nessaDied = async (abort: AbortSignal): Promise<never> => {
    let failed = 0
    while (failed < TRIES_BEFORE_DEAD) {
      if (abort.aborted) throw new Error(String(abort.reason))
      failed = await boxes().then(
        () => 0,
        () => failed + 1,
      )
      await timer.sleep(LOOK_AGAIN_MS)
    }
    throw new Error("Nessa's server stopped answering")
  }
  const follow = async (abort: AbortSignal) => {
    const shown = new Map<string, string>()
    const show = (who: string, what: unknown) => {
      const line = JSON.stringify(what)
      if (shown.get(who) === line) return
      shown.set(who, line)
      say(`  ${who}: ${line}`)
    }
    while (!abort.aborted) {
      await boxes().then(
        (listed) => show("Nessa", listed),
        (error: unknown) => show("Nessa", String(error)),
      )
      await cloud.machines().then(
        (listed) =>
          show(
            "cloud",
            listed
              .filter(({ id }) => !before.has(id))
              .map((machine) =>
                Object.fromEntries(
                  SHOWN.flatMap((name) =>
                    Object.hasOwn(machine, name) ? [[name, machine[name]]] : [],
                  ),
                ),
              ),
          ),
        (error: unknown) => show("cloud", String(error)),
      )
      await timer.sleep(2 * LOOK_AGAIN_MS, abort)
    }
  }
  return { boxes, inTheCloud, areInThisAccount, nessaDied, follow }
}

export function keepWhatNessaWrote({ world }: CheckContext, kept: string, key: string) {
  assert.ok(world.gateway)
  const directory = world.gateway.directory
  const keep = (name: string, text: string) =>
    writeFileSync(join(kept, name), text.replaceAll(key, "[the key]"), { mode: 0o600 })
  keep("run.log", said.join(""))
  keep("server.log", world.server.output())
  for (const entry of readdirSync(directory, { recursive: true, withFileTypes: true })) {
    const file = join(entry.parentPath, entry.name)
    const inside = relative(directory, file)
    if (!entry.isFile() || !/audit.*\.jsonl$|\.log$/.test(inside)) continue
    keep(inside.replaceAll("/", "__"), readFileSync(file, "utf8"))
  }
  say(`what Nessa wrote is kept in ${kept}`)
}

export type MachinesOfThisRun = Awaited<ReturnType<typeof machinesOfThisRun>>

async function atMost<T>(ms: number, work: Promise<T>): Promise<T | undefined> {
  const ended = new AbortController()
  const late = timer.sleep(ms, ended.signal).then(() => undefined)
  return Promise.race([work, late]).finally(() => ended.abort())
}

async function askNessaToDelete(client: PersonClient, made: MachinesOfThisRun) {
  const { items: sessions } = await client.sessions.list()
  for (const { sessionId } of sessions) await client.sessions.delete({ sessionId })
  for (const { boxId } of await made.boxes()) await client.machines.deleteBox({ boxId })
}

export async function deleteEverythingMade(
  client: PersonClient,
  cloud: Cloud,
  made: MachinesOfThisRun,
  lateMs: number,
) {
  await made.boxes().catch(told)
  await atMost(2 * MINUTE, askNessaToDelete(client, made).catch(told))
  const last = { found: "nothing was read" }
  const gone = () =>
    waitFor(
      async () => {
        const listed = await atMost(10_000, made.boxes().catch(told))
        try {
          const { ours, others } = await made.inTheCloud()
          const unsure = listed === undefined ? others : []
          last.found = JSON.stringify({ ours, unsure, nessa: listed })
          for (const id of ours) {
            say(`deleting ${id} in the cloud directly`)
            await cloud.delete(id)
          }
          if (ours.length + unsure.length + (listed?.length ?? 0) === 0) return true
        } catch (error) {
          told(error)
        }
        await timer.sleep(5_000)
        return false
      },
      (done) => done,
      AbortSignal.timeout(20 * MINUTE),
      "the cloud to have none of this run's machines",
    )
  try {
    await gone()
    say("the cloud has no machine of this run; looking once more in a while")
    await timer.sleep(lateMs)
    await gone()
  } catch (error) {
    const byHand = `DELETE BY HAND on the cloud's site: ${last.found}`
    say(byHand)
    throw new Error(byHand, { cause: error })
  }
  const { others } = await made.inTheCloud()
  if (others.length > 0)
    say(`not this run's by their names, but new: ${others.join(", ")}. Look at them`)
  say("the cloud itself has no machine of this run")
}
