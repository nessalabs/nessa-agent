// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../../clock"
import { loadWorkspace, openSession } from "../../adapters/store/commands"
import { workspaceActions } from "../../adapters/store/slice"
import type { SetupSource } from "../../application/ports"
import type { ChatSetup, SetupAnswer, SetupStep } from "../../model/chat-setup"
import { emptyTranscript } from "../../model/transcript"
import { fakeSource, settle, testStore } from "../../testing"
import { SetupProvider } from "../chrome/setup-source"
import { SetupCard } from "./setup-card"

const sessionId = "c"
const commands = ["pnpm install --frozen-lockfile", "uv sync --frozen"]
const asks: ChatSetup = { state: "asks", commands }
const running: ChatSetup = { state: "running", commands }
const failed: ChatSetup = {
  state: "failed",
  commands,
  at: 1,
  trouble: "tool-missing",
  said: "sh: uv: not found",
}

let host: HTMLDivElement
let root: Root
beforeEach(() => {
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  vi.useRealTimers()
})

async function shown(setup: ChatSetup | null) {
  const gateway = {
    setup,
    reads: 0,
    steps: [] as SetupStep[],
    answer: "done" as SetupAnswer,
  }
  const setups: SetupSource = {
    async read() {
      gateway.reads += 1
      return gateway.setup
    },
    async step(_, step) {
      gateway.steps.push(step)
      return gateway.answer
    },
  }
  const source = fakeSource()
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(openSession({ sessionId }))
  let revision = 1
  const works = (since: number | null) =>
    act(async () => {
      revision += 1
      store.dispatch(
        workspaceActions.transcriptLoaded({
          transcript: {
            ...emptyTranscript(sessionId),
            revision,
            activity: since === null ? null : { label: "Thinking", since },
          },
        }),
      )
      await settle()
    })
  await works(null)
  await act(async () => {
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 0} elapsed={() => 0}>
          <SetupProvider source={setups}>
            <SetupCard sessionId={sessionId} />
          </SetupProvider>
        </ClockProvider>
      </Provider>,
    )
    await settle()
  })
  return { gateway, source, works }
}

const drawn = (state: string) => host.querySelector(`[data-chat-setup="${state}"]`)
const press = (name: string) =>
  act(async () => {
    const found = [...host.querySelectorAll("button")].find(
      (each) => (each.getAttribute("aria-label") ?? each.textContent) === name,
    )
    if (!found) throw new Error(`No button ${name}`)
    found.click()
    await settle()
  })

it("[WTSETUP-007|test|the-question] asks with the commands once the agent is done with its turn", async () => {
  const { gateway, works } = await shown(asks)
  await works(1)
  expect(drawn("asks")).toBeNull()
  await works(null)
  expect([...host.querySelectorAll("li")].map((each) => each.textContent)).toEqual(
    commands,
  )
  gateway.answer = "changed-meanwhile"
  await press("Run")
  expect(host.querySelector('[role="status"]')?.textContent).toBe(
    "This changed meanwhile.",
  )
  gateway.answer = "done"
  gateway.setup = null
  await press("Don’t run")
  expect(gateway.steps).toEqual([
    { kind: "answer", commands, allows: true },
    { kind: "answer", commands, allows: false },
  ])
  expect(host.textContent).toBe("")
})

it("[WTSETUP-007|test|while-it-runs][WTSETUP-007|test|when-it-went-well] shows one quiet line until it is done", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] })
  const { gateway, works } = await shown(running)
  await works(1)
  expect(drawn("running")?.textContent).toBe("Getting the project ready")
  const before = gateway.reads
  gateway.setup = { state: "done", commands }
  await act(async () => {
    vi.advanceTimersByTime(2_000)
    await settle()
  })
  expect(gateway.reads).toBe(before + 1)
  expect(host.textContent).toBe("")
  await act(async () => {
    vi.advanceTimersByTime(20_000)
    await settle()
  })
  expect(gateway.reads).toBe(before + 1)
})

it("[WTSETUP-007|test|when-it-failed] says why, shows the log and tries again", async () => {
  const { gateway } = await shown(failed)
  expect(drawn("failed")?.textContent).toContain("uv isn’t installed.")
  expect(host.querySelector("pre")).toBeNull()
  await press("Show log")
  expect(host.querySelector("pre")?.textContent).toBe("sh: uv: not found")
  gateway.setup = running
  await press("Try again")
  expect(gateway.steps).toEqual([{ kind: "again" }])
  expect(drawn("running")).not.toBeNull()
})

it("[WTSETUP-007|test|when-it-failed] asks the agent to look and closes once that is sent", async () => {
  const { gateway, source } = await shown(failed)
  source.refuse("send", "unavailable")
  await press("Ask the agent to look")
  expect(gateway.steps).toEqual([])
  source.refuse("send", undefined)
  await press("Ask the agent to look")
  const sent = source.calls.filter(([method]) => method === "send")
  expect(JSON.stringify(sent.at(-1))).toContain("Find out why and fix it")
  expect(gateway.steps).toEqual([{ kind: "close" }])
  expect(sent).toHaveLength(2)
  await press("Close")
  expect(gateway.steps).toEqual([{ kind: "close" }, { kind: "close" }])
})
