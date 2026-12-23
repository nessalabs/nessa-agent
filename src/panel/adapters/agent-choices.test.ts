import { expect, it, vi } from "vitest"
import {
  following,
  type AgentsListResult,
  type FollowHeard,
  type FollowLink,
  type FollowOptions,
  type NessaClient,
} from "@nessa/client"
import { followAgentChoices } from "./agent-choices"

type Heard = FollowHeard<AgentsListResult, unknown>

function gateway() {
  const opens: { heard: Heard; stopped: boolean }[] = []
  const link = (): FollowLink<AgentsListResult, unknown> => {
    const mine = new Map<number, (typeof opens)[number]>()
    return {
      watch(heard) {
        heard.connected(true)
        return () => undefined
      },
      open(open, _after, heard) {
        const opened = { heard, stopped: false }
        mine.set(open, opened)
        opens.push(opened)
      },
      stop(open) {
        mine.get(open)!.stopped = true
      },
    }
  }
  const timing = { after: () => () => undefined, chance: () => 0 }
  const client = {
    agents: { follow: (options: FollowOptions) => following(link(), timing, options) },
  } as unknown as NessaClient
  const send = (open: number, change: AgentsListResult) =>
    opens[open].heard.part({ whole: true, change })
  return { client, opens, send }
}

/** A retry the test lets go by hand. */
function retries() {
  const waiting: (() => void)[] = []
  return {
    retry: () => new Promise<void>((resolve) => waiting.push(resolve)),
    waiting,
  }
}

/** Two catalogs told apart by Claude's hooks switch. */
const catalog = (claude: "on" | "off"): AgentsListResult => ({
  agents: [],
  defaultAgent: "claude",
  nativeHooks: { claude, codex: "off" },
  catalog: { revision: 1, source: "baseline", overrideState: "none" },
  snapshotId: 1,
  gatewayEpoch: "0123456789abcdef0123456789abcdef",
  launchSources: [],
  runtimes: [],
})

const settle = () => new Promise<void>((resolve) => setTimeout(resolve, 0))

it("shows each catalog the gateway sends, with the agent setup chose", async () => {
  const { client, send } = gateway()
  const show = vi.fn()
  const stop = followAgentChoices(
    () => client,
    retries().retry,
    async () => "codex",
  )(show)
  await settle()
  send(0, catalog("off"))
  await settle()
  expect(show).toHaveBeenLastCalledWith({
    catalog: catalog("off"),
    chosenAgent: "codex",
  })
  send(0, catalog("on"))
  await settle()
  expect(show).toHaveBeenLastCalledWith({
    catalog: catalog("on"),
    chosenAgent: "codex",
  })
  expect(show).toHaveBeenCalledTimes(2)
  stop()
})

it("never shows an older catalog over a newer one whose agent was answered first", async () => {
  const { client, send } = gateway()
  const answers: ((agent: string | undefined) => void)[] = []
  const show = vi.fn()
  const stop = followAgentChoices(
    () => client,
    retries().retry,
    () => new Promise((resolve) => answers.push(resolve)),
  )(show)
  await settle()
  send(0, catalog("off"))
  await settle()
  send(0, catalog("on"))
  await settle()
  answers[1](undefined)
  answers[0](undefined)
  await settle()
  expect(show).toHaveBeenCalledExactlyOnceWith({
    catalog: catalog("on"),
    chosenAgent: undefined,
  })
  stop()
})

it("stops the follow when stopped and shows nothing it says after", async () => {
  const { client, opens, send } = gateway()
  const show = vi.fn()
  const stop = followAgentChoices(
    () => client,
    retries().retry,
    async () => undefined,
  )(show)
  await settle()
  stop()
  expect(opens[0].stopped).toBe(true)
  send(0, catalog("off"))
  await settle()
  expect(show).not.toHaveBeenCalled()
})

it("follows again on the retry after a refusal", async () => {
  const { client, opens, send } = gateway()
  const { retry, waiting } = retries()
  const warned = vi.spyOn(console, "warn").mockReturnValue()
  const show = vi.fn()
  const stop = followAgentChoices(
    () => client,
    retry,
    async () => undefined,
  )(show)
  await settle()
  opens[0].heard.ended({ again: false, refusal: new Error("forbidden") })
  await settle()
  expect(warned).toHaveBeenCalledOnce()
  warned.mockRestore()
  expect([opens.length, waiting.length]).toEqual([1, 1])
  waiting[0]()
  await settle()
  expect(opens).toHaveLength(2)
  send(0, catalog("off"))
  send(1, catalog("on"))
  await settle()
  expect(show).toHaveBeenCalledExactlyOnceWith({
    catalog: catalog("on"),
    chosenAgent: undefined,
  })
  stop()
  expect(opens[1].stopped).toBe(true)
})

it("waits for the retry when there is no gateway to follow", async () => {
  const { client, opens } = gateway()
  const { retry, waiting } = retries()
  let current: NessaClient | null = null
  const stop = followAgentChoices(
    () => current,
    retry,
    async () => undefined,
  )(vi.fn())
  await settle()
  expect(waiting).toHaveLength(1)
  current = client
  waiting[0]()
  await settle()
  expect(opens).toHaveLength(1)
  stop()
})

it("shows a choice setup recorded against the catalog already shown", async () => {
  const { client, send } = gateway()
  const show = vi.fn()
  let agent = "claude"
  let recorded: (() => void) | undefined
  const unlisten = vi.fn()
  const stop = followAgentChoices(
    () => client,
    retries().retry,
    async () => agent,
    (listener) => {
      recorded = listener
      return unlisten
    },
  )(show)
  // Nothing shown yet: there is no catalog to show the choice against.
  recorded?.()
  await settle()
  expect(show).not.toHaveBeenCalled()
  send(0, catalog("off"))
  await settle()
  expect(show).toHaveBeenLastCalledWith({
    catalog: catalog("off"),
    chosenAgent: "claude",
  })
  // A replay finished on another agent, and the gateway sent no new catalog.
  agent = "codex"
  recorded?.()
  await settle()
  expect(show).toHaveBeenLastCalledWith({
    catalog: catalog("off"),
    chosenAgent: "codex",
  })
  stop()
  expect(unlisten).toHaveBeenCalledTimes(1)
  recorded?.()
  await settle()
  expect(show).toHaveBeenCalledTimes(2)
})
