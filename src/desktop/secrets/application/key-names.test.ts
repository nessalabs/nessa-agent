import { expect, it } from "vitest"
import type { Answered, SavedSecrets, SecretsGateway } from "../model/named-secrets"
import { withKeyNames } from "./key-names"

type Call = "keep" | "revoke" | "list" | "keep-elsewhere"
const calls: readonly Call[] = ["keep", "revoke", "list", "keep-elsewhere"]

function slowGateway() {
  const given = new Map<string, Set<string>>([["chat", new Set(["OLD_KEY"])]])
  const waiting: { act: () => void; reply?: () => void }[] = []
  const names = (sessionId = "") => [...(given.get(sessionId) ?? [])].sort()
  const answers = (sessionId: string | undefined, act: () => void) =>
    new Promise<Answered<SavedSecrets>>((resolve) => {
      const all = () =>
        [...new Set([...given.values()].flatMap((set) => [...set]))].sort()
      const call: (typeof waiting)[number] = {
        act: () => {
          act()
          const items = all().map((name) => ({
            name,
            lastFour: "6789",
            keptIn: "memory" as const,
            inSession: names(sessionId).includes(name),
          }))
          call.reply = () => {
            waiting.splice(waiting.indexOf(call), 1)
            resolve({ ok: true, value: { items, vaultLocked: false } })
          }
        },
      }
      waiting.push(call)
    })
  const give = (name: string, sessionId: string) =>
    answers(sessionId, () => {
      given.set(sessionId, new Set([...(given.get(sessionId) ?? []), name]))
    })
  const gateway: SecretsGateway = {
    list: (sessionId) => answers(sessionId, () => {}),
    keep: (row, _keepIn, sessionId) => give(row.name, sessionId),
    lend: give,
    replace: (_name, _value, sessionId) => answers(sessionId, () => {}),
    revoke: (name, sessionId) =>
      answers(sessionId, () => void given.get(sessionId)?.delete(name)),
    forget: () => answers(undefined, () => {}),
  }
  return { gateway, waiting, names }
}

const heard = async () => {
  for (let turn = 0; turn < 6; turn++) await Promise.resolve()
}

async function play(choices: readonly number[]) {
  const { gateway, waiting, names } = slowGateway()
  const keys = withKeyNames(gateway)
  const chat = keys.chat("chat")
  const other = keys.chat("other")
  chat.subscribe(() => {})
  other.subscribe(() => {})
  const row = (name: string) => ({ name, service: undefined, value: "" })
  const start: Record<Call, () => unknown> = {
    keep: () => keys.keep(row("NEW_KEY"), "memory", "chat"),
    revoke: () => keys.revoke("OLD_KEY", "chat"),
    list: () => keys.list("chat"),
    "keep-elsewhere": () => keys.keep(row("OTHER_KEY"), "memory", "other"),
  }
  const toStart = [...calls]
  for (let step = 0; toStart.length > 0 || waiting.length > 0; step++) {
    const moves = [
      ...waiting.map((call) => () => (call.reply ?? call.act)()),
      ...toStart.slice(0, 1).map((call) => () => {
        toStart.shift()
        void start[call]()
      }),
    ]
    moves[(choices[step] ?? 0) % moves.length]?.()
    await heard()
  }
  const shown = (watched: typeof chat) =>
    (watched.snapshot().saved?.items ?? [])
      .filter(({ inSession }) => inSession)
      .map(({ name }) => name)
  return { chat: shown(chat), other: shown(other), names }
}

it("[CHATSECRET-005|test|changes-that-overlap] shows what the gateway has, however its answers cross", async () => {
  let seed = 1
  const next = () => (seed = (seed * 48271) % 2147483647)
  for (let run = 0; run < 1500; run++) {
    const choices = Array.from({ length: 40 }, next)
    const end = await play(choices)
    expect(end.chat, choices.join()).toEqual(end.names("chat"))
    expect(end.other, choices.join()).toEqual(end.names("other"))
  }
})
