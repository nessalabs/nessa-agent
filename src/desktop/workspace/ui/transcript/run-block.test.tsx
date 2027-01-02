// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it } from "vitest"
import { ClockProvider } from "../../../../clock"
import { makeDesktopStore } from "../../../store"
import { terminalsListed } from "../../adapters/store/commands"
import type { TerminalSource, TerminalView } from "../../application/ports"
import { createQuestionFlights } from "../../application/question-flights"
import { runRequestId } from "../../model/run-block"
import type { TerminalEntry } from "../../model/terminal"
import { fakeSource, keptFilter, testIndex, silentChatActs } from "../../testing"
import { TerminalSourceProvider } from "../terminals/terminal-source"
import { RunBlock } from "./run-block"

let host: HTMLDivElement
let root: Root

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  class Observer {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  Object.assign(globalThis, { ResizeObserver: Observer, IntersectionObserver: Observer })
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
})

const base = "run m 0 at"
const running: TerminalEntry = {
  id: "t_1",
  title: "echo hi",
  kind: "run",
  channelId: "desktop",
  conversationId: "a",
  requestId: runRequestId(base, "1"),
  folder: "/tmp/project",
  shell: "/bin/zsh",
  runsOn: "here",
  startedAtMs: 1_000,
  state: "running",
}
const exited: TerminalEntry = {
  ...running,
  state: "exited",
  exitStatus: 0,
  endedAtMs: 2_000,
}

const terminals: TerminalSource = {
  follow: () => () => {},
  open: async () => running,
  view: () =>
    ({
      subscribe: () => () => {},
      fit: () => {},
      focus: () => {},
      input: () => {},
      history: () => {},
      release: () => {},
    }) as unknown as TerminalView,
  input: () => {},
  close: async () => {},
  rename: async () => {},
}

const pointerOver = (element: Element) =>
  act(async () => {
    element.dispatchEvent(new MouseEvent("pointermove", { bubbles: true }))
  })

it.each(["workspace-transcript", "agents-peek"])(
  "[RUNBLK-002|test|box-waits-for-the-pointer-to-leave-the-chat] in .%s an ended run keeps its box until the pointer leaves",
  async (surface) => {
    const store = makeDesktopStore({
      workspace: fakeSource(testIndex()),
      terminals,
      now: () => 1000,
      newId: () => "id",
      measure: () => ({ width: 1400, height: 900, spare: 240 }),
      overviewFilter: keptFilter(),
      questionFlights: createQuestionFlights(),
      chatActs: silentChatActs,
    })
    store.dispatch(terminalsListed({ terminals: { [running.id]: running } }))
    await act(async () => {
      root.render(
        <ClockProvider now={() => 1000} elapsed={() => 0}>
          <Provider store={store}>
            <TerminalSourceProvider source={terminals}>
              <div className={surface}>
                <button type="button" data-other-button />
                <RunBlock
                  fence={{ code: "echo hi", language: "bash", at: "at" }}
                  conversationId="a"
                  base={base}
                />
              </div>
              <p data-outside />
            </TerminalSourceProvider>
          </Provider>
        </ClockProvider>,
      )
    })
    const find = (selector: string) => {
      const found = host.querySelector<HTMLElement>(selector)
      if (!found) throw new Error(`expected ${selector}`)
      return found
    }
    const row = document.createElement("div")
    row.dataset.slot = "terminal-row"
    row.textContent = "hi"
    find('[data-slot="terminal-grid"]').append(row)
    const fitted = () => find("[data-run-output]").style.getPropertyValue("--run-printed")

    await pointerOver(find("[data-other-button]"))
    await act(async () => {
      store.dispatch(terminalsListed({ terminals: { [exited.id]: exited } }))
    })
    expect(find("[data-run-block]").dataset.runState).toBe("exited")
    expect(fitted()).toBe("")

    await pointerOver(find("[data-outside]"))
    expect(fitted()).toBe("0px")
  },
)
