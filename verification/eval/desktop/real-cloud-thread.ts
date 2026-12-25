#!/usr/bin/env node
import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join, relative } from "node:path"
import { fileURLToPath } from "node:url"
import { parseArgs } from "node:util"
import type { CheckContext, PersonClient } from "../src/api.ts"
import { chaos, gateway, mock, systemProcesses, waitFor } from "../src/index.ts"
import { sendText } from "../src/client-steps.ts"
import { lateStops, withWorld } from "../src/story.ts"
import { realTimer } from "../src/time.ts"
import { startWorld } from "../src/world.ts"
import { replyText, waitForTurn } from "../turns/turns.ts"
import { TOLD, agentTool, chatWith, filesWith } from "./away-threads.ts"
import { pretendBoxCloud } from "./pretend-box-cloud.ts"

const USAGE = `Usage: node verification/eval/desktop/real-cloud-thread.ts --pretend | --spend-money

Runs one thread on one new machine, once, and deletes the machine.
--pretend      the pretend cloud and mock agents, for free
--spend-money  a real Boat machine and real Claude messages. It needs
               ANTHROPIC_API_KEY, the \`boat\` command signed in to the same
               account, and NESSA_TEST_BOXES with the test build and the time
               after which Boat itself stops the machine (an hour at most)`

const MINUTE = 60_000
const IDLE_SECONDS = 20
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
const FILE = "made-there.txt"
const FIRST = `Create a file named ${FILE} in the current folder that holds exactly the word: hello. Then answer with only: first done`
const SECOND = `Add a second line with the word: again to ${FILE}. Then answer with only: second done`

type CloudMachine = { readonly id: string } & Readonly<Record<string, unknown>>
type Cloud = {
  machines(): Promise<readonly CloudMachine[]>
  delete(id: string): Promise<void>
}

const timer = realTimer()
const started = timer.now()
const said: string[] = []
const say = (line: string) => {
  said.push(`${Math.round((timer.now() - started) / 1000)}s  ${line}\n`)
  process.stdout.write(said.at(-1) ?? "")
}
const outliveTheTerminal = () => {
  for (const stream of [process.stdout, process.stderr])
    stream.on("error", () => undefined)
}

const within = (abort: AbortSignal, minutes: number) =>
  AbortSignal.any([abort, AbortSignal.timeout(minutes * MINUTE)])

async function signInToBoat(client: PersonClient, abort: AbortSignal) {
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

function boatItself(): Cloud {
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

function checkTestBoxes(path: string) {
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

const inOneWorld = (body: (context: CheckContext) => Promise<void>) =>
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

async function checkReadsTestBoxes() {
  const { result } = await inOneWorld(({ world }) =>
    world.server.restart({ env: { NESSA_TEST_BOXES: "/there-is-no-such-file" } }),
  )
  assert.match(
    JSON.stringify(result),
    /NESSA_TEST_BOXES can't be read/,
    "this server ignores NESSA_TEST_BOXES: build it again",
  )
}

const told = (error: unknown): undefined => {
  say(`trying again: ${String(error)}`)
}

async function machinesOfThisRun(client: PersonClient, cloud: Cloud) {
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

function keepWhatNessaWrote({ world }: CheckContext, kept: string, key: string) {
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

type MachinesOfThisRun = Awaited<ReturnType<typeof machinesOfThisRun>>

async function askNessaToDelete(client: PersonClient, made: MachinesOfThisRun) {
  const { items: sessions } = await client.sessions.list()
  for (const { sessionId } of sessions) await client.sessions.delete({ sessionId })
  for (const { boxId } of await made.boxes()) await client.machines.deleteBox({ boxId })
}

async function deleteEverythingMade(
  client: PersonClient,
  cloud: Cloud,
  made: MachinesOfThisRun,
  lateMs: number,
) {
  await made.boxes().catch(told)
  await Promise.race([
    askNessaToDelete(client, made).catch(told),
    timer.sleep(2 * MINUTE),
  ])
  const last = { found: "nothing was read" }
  const gone = () =>
    waitFor(
      async () => {
        const listed = await Promise.race([
          made.boxes().catch(told),
          timer.sleep(10_000).then(() => undefined),
        ])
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

async function runOnce(
  context: CheckContext,
  environment: Readonly<Record<string, string>>,
  key: string,
  cloud: Cloud,
  real: boolean,
) {
  const { abort, world } = context
  const { ask, claude, client, project } = await chatWith(context, environment, {
    machineIdleSeconds: IDLE_SECONDS,
    maxMachines: 1,
  })
  if (real) await signInToBoat(client, abort)
  const made = await machinesOfThisRun(client, cloud)
  await client.agents.setAwayKey({ agent: "claude", key })
  const play = async (path: string, text: string, reply: string) => {
    if (real) return
    await claude.queueTurn({
      steps: [
        { do: "write", path, text },
        { do: "text", chunks: [reply] },
        { do: "end" },
      ],
    })
  }
  const answerTo = async (threadId: string, prompt: string) => {
    const answered = new AbortController()
    const { turn } = await Promise.race([
      waitForTurn(
        client,
        threadId,
        new Set(),
        prompt,
        within(abort, 15),
        "the thread's answer",
      ),
      made.nessaDied(AbortSignal.any([abort, answered.signal])),
    ]).finally(() => answered.abort())
    assert.equal(turn.status, "completed", JSON.stringify(turn))
    return replyText(turn)
  }

  const kept = mkdtempSync(join(tmpdir(), "nessa-real-cloud-"))
  const over = new AbortController()
  const following = made.follow(over.signal)
  try {
    await play(FILE, "hello\n", "first done")
    say("asking for a thread on a new machine")
    const [threadId, folder] = await ask("start a thread on a new machine", [
      agentTool("create_thread", "thread", {
        access: "auto",
        agent: "claude",
        message: FIRST,
        where: "new",
      }),
      {
        do: "text",
        chunks: [TOLD, "${thread.threadId} | ${thread.where.folder}"],
      },
    ])
    assert.ok(folder?.startsWith("/"), "the thread has no folder here")
    const [firstAnswer] = await Promise.all([
      answerTo(threadId, FIRST),
      made.areInThisAccount(abort).then(() => say("the cloud lists the new machine")),
    ])
    assert.match(firstAnswer, /first done/i)
    say("the agent there signed in with the key and answered")
    assert.equal(readFileSync(join(folder, FILE), "utf8").trim(), "hello")
    assert.equal(readFileSync(join(folder, "kept.txt"), "utf8"), "not committed\n")
    say("its file came home")

    await waitFor(
      made.boxes,
      (now) => now.every(({ state }) => state === "sleeping"),
      within(abort, 5),
      "the idle machine to be stopped",
    )
    say("the idle machine was stopped")

    await play(FILE, "hello\nagain\n", "second done")
    await sendText(client, threadId, SECOND)
    assert.match(await answerTo(threadId, SECOND), /second done/i)
    assert.match(readFileSync(join(folder, FILE), "utf8"), /^hello\s+again\s*$/)
    say("a second message woke it and its change came home")

    const [closed] = await ask("close the thread", [
      agentTool("close_thread", "closed", { threadId }),
      { do: "text", chunks: [TOLD, "${closed.threadId}"] },
    ])
    assert.equal(closed, threadId)
    await waitFor(
      made.boxes,
      (now) => now.length === 0,
      within(abort, 5),
      "the closed thread's machine to be deleted",
    )
    await waitFor(
      made.inTheCloud,
      ({ ours }) => ours.length === 0,
      within(abort, 1),
      "the cloud itself to have dropped that machine",
    )
    say("closing the thread deleted its machine")
    assert.ok(world.gateway)
    assert.deepEqual(filesWith(world.gateway.directory, key), [])
    assert.deepEqual(filesWith(project, key), [])
    say("the key is in no file here")
  } catch (error) {
    say(`failed, now deleting what was made: ${String(error)}`)
    throw error
  } finally {
    try {
      await deleteEverythingMade(client, cloud, made, real ? 130_000 : 2_000)
    } finally {
      over.abort()
      await following.catch(told)
      try {
        keepWhatNessaWrote(context, kept, key)
      } catch (error) {
        told(error)
      }
      await client.agents.deleteAwayKey({ agent: "claude" }).catch(told)
      if (real) await client.machines.disconnectBoat().catch(told)
    }
  }
}

async function main() {
  outliveTheTerminal()
  const { values } = parseArgs({
    options: { pretend: { type: "boolean" }, "spend-money": { type: "boolean" } },
  })
  const real = values["spend-money"] === true
  if (real === (values.pretend === true)) throw new Error(USAGE)
  const key = real ? process.env.ANTHROPIC_API_KEY : "sk-ant-made-up-0123456789-abcdef-0"
  const testBoxes = process.env.NESSA_TEST_BOXES
  if (real && (!key || !testBoxes)) throw new Error(USAGE)

  const boat = boatItself()
  if (real) {
    checkTestBoxes(testBoxes ?? "")
    say(`Boat has ${(await boat.machines()).length} machines, which stay as they are`)
  }

  const stop = new AbortController()
  for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"] as const)
    process.on(signal, () => stop.abort(`stopped by ${signal}`))

  await checkReadsTestBoxes()
  const { result } = await inOneWorld(async (context) => {
    const stoppable = { ...context, abort: stop.signal }
    if (real)
      return runOnce(
        stoppable,
        { NESSA_TEST_BOXES: testBoxes ?? "" },
        key ?? "",
        boat,
        true,
      )
    const cloud = pretendBoxCloud(context.world.gateway?.namespace)
    try {
      await runOnce(
        stoppable,
        cloud.environment,
        key ?? "",
        {
          machines: async () => cloud.machines().map((id) => ({ id })),
          delete: async (id) =>
            rmSync(join(cloud.environment.NESSA_CLOUD_BOX_HOST, "vms", id), {
              recursive: true,
            }),
        },
        false,
      )
    } finally {
      cloud.close()
    }
  })
  if (result.status !== "passed") throw new Error(JSON.stringify(result, null, 2))
  say("passed")
}

main().catch((error: unknown) => {
  process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`)
  process.exitCode = 1
})
