import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { ConversationView } from "@nessa/client"
import { openChat, revise } from "../../desktop/artifacts.ts"
import { libraryRows } from "../../desktop/library.ts"
import { end, publish, say, writeFile } from "../../desktop/steps/artifacts.ts"
import type { PersonClient } from "../../src/api.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

const SEED = 7919
const ROUNDS = 6
const CHATS = 3
const MESSAGES = 4
const ENDED = new Set(["completed", "failed", "cancelled"])

interface Sent {
  readonly chat: string
  readonly name: string
  taken: boolean
}
interface Kept {
  readonly chat: string
  readonly written: Set<string>
  version: number
  text: string
}

const pause = (ms: number) => new Promise((done) => setTimeout(done, ms))

function chances(seed: number): () => number {
  let state = seed
  return () => {
    state = (state * 1103515245 + 12345) % 2147483648
    return state / 2147483648
  }
}

const spoken = (view: ConversationView) =>
  view.messages
    .flatMap((message) => message.parts.map((part) => part.text ?? ""))
    .join("")

function checkMessages(
  chats: readonly string[],
  views: readonly ConversationView[],
  sent: readonly Sent[],
): void {
  for (const { chat, name, taken } of sent) {
    const shown = views.flatMap((view, at) =>
      view.messages
        .filter((each) => each.userText === `Prompt ${name}` && !each.resumedFrom)
        .map(() => chats[at]),
    )
    assert.deepEqual(shown, taken ? [chat] : shown.slice(0, 1), `Prompt ${name} once`)
    assert.ok(
      shown.every((each) => each === chat),
      `Prompt ${name} in its own chat`,
    )
    const said = views.filter((view) => spoken(view).includes(`Reply ${name}.`))
    const holding = views.filter((view) =>
      (view.artifacts ?? []).some((each) => each.name === `${name}.md`),
    )
    assert.ok(said.length <= 1 && holding.length <= 1, `${name} is in one chat`)
    if (said.length === 1)
      assert.deepEqual(holding, said, `${name}.md is beside its reply`)
  }
}

async function checkFiles(
  owner: PersonClient,
  chats: readonly string[],
  views: readonly ConversationView[],
  files: Map<string, Kept>,
): Promise<void> {
  views.forEach((view, at) => {
    for (const { artifactId, name } of view.artifacts ?? []) {
      if (files.has(artifactId)) continue
      const text = `# ${name}\n`
      files.set(artifactId, {
        chat: chats[at],
        written: new Set([text]),
        version: 1,
        text,
      })
    }
  })
  for (const [id, { chat, written, text }] of files) {
    const listed = (views[chats.indexOf(chat)].artifacts ?? []).find(
      (each) => each.artifactId === id,
    )
    assert.ok(listed, `${id} is still in its chat`)
    const bytes = await owner.attachments.fetch(chat, listed)
    const held = Buffer.from(await bytes.arrayBuffer()).toString("utf8")
    assert.ok(written.has(held), `${id} holds only what was written to it`)
    assert.equal(held, text, `${id} holds the last text that was taken`)
  }
  const { rows, whole } = await libraryRows(owner)
  assert.ok(whole, "the Library was read whole")
  assert.deepEqual(
    rows.map((row) => row.artifactId).sort(),
    [...files.keys()].sort(),
    "the Library lists each file once",
  )
}

export default story(
  {
    rule: "TURN-016",
    scenario: "several-chats-through-kills",
    needs: ["world.local", "agent.mock", "artifact.library"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const chance = chances(SEED)
    const codex = world.agent("codex")
    let owner = await people.owner.client()
    const chats = await Promise.all(Array.from({ length: CHATS }, () => openChat(owner)))
    const sent: Sent[] = []
    const files = new Map<string, Kept>()

    for (let round = 0; round < ROUNDS; round += 1) {
      const work: Promise<unknown>[] = []
      const again: (() => Promise<unknown>)[] = []
      for (let at = 0; at < MESSAGES; at += 1) {
        const chat = chats[Math.floor(chance() * chats.length)]
        const name = `r${round}m${at}`
        const steps = [
          writeFile(`outputs/${name}.md`, `# ${name}.md\n`),
          publish(`outputs/${name}.md`),
          say(`Reply ${name}.`),
          end,
        ]
        for (let tries = 0; tries < 40; tries += 1) {
          const queued = await codex.queueTurn({ steps }).then(
            () => true,
            () => false,
          )
          if (queued) break
          await pause(100)
        }
        const message: Sent = { chat, name, taken: false }
        sent.push(message)
        const prepared = owner.conversation.prepare(chat, `Prompt ${name}`)
        const submit = () =>
          owner.conversation.submit(prepared).then(
            () => (message.taken = true),
            () => undefined,
          )
        work.push(pause(chance() * 200).then(submit))
        if (chance() < 0.4) work.push(pause(chance() * 200).then(submit))
        again.push(submit)
      }
      for (const [id, file] of files) {
        if (chance() < 0.5) continue
        const text = `# ${id} in round ${round}\n`
        const requestId = randomUUID()
        const base = file.version
        file.written.add(text)
        const write = async () => {
          await revise(owner, file.chat, id, base, text, requestId)
          file.version = base + 1
          file.text = text
        }
        work.push(
          pause(chance() * 300)
            .then(write)
            .catch(() => undefined),
        )
        again.push(() =>
          waitFor(
            () =>
              write().then(
                () => true,
                () => false,
              ),
            (taken) => taken,
            abort,
            "a change to be taken once the gateway is back",
          ),
        )
      }
      if (chance() < 0.75) {
        await pause(chance() * 900)
        await world.faults.kill("gateway", "SIGKILL")
        await Promise.race([Promise.allSettled(work), pause(1500)])
        await world.faults.restart("gateway")
        owner = await people.owner.client()
      } else {
        await Promise.allSettled(work)
      }
      await Promise.all(again.map((each) => each()))
      const views = await waitFor(
        () => Promise.all(chats.map((chat) => owner.conversation.read(chat))),
        (all) =>
          all.every((view) => view.messages.every((each) => ENDED.has(each.status))),
        abort,
        "every message to end",
      )
      const recent = sent.filter((each) => each.name.startsWith(`r${round}m`))
      checkMessages(chats, views, recent)
      await checkFiles(owner, chats, views, files)
    }
  },
)
