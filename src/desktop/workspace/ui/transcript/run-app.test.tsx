// @vitest-environment jsdom
import { act, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, onTestFinished, vi } from "vitest"
import { changeFeatures } from "../../../app-mode/adapters/app-mode-preference"
import type { ServicesSource } from "../../../services/application/ports"
import { noServers } from "../../../services/model/found-server"
import { notRunning, troubleWords } from "../../../services/model/run-app"
import type { Service, ServiceRefusal } from "../../../services/model/service"
import { ServicesContext } from "../../../services/ui/services-context"
import { sampleTools } from "../../../tools/adapters/sample-tools"
import { toolChoices } from "../../../tools/application/tool-choices"
import { ToolsContext } from "../../../tools/ui/tools-context"
import {
  followWorkspace,
  loadWorkspace,
  openSession,
} from "../../adapters/store/commands"
import { previewLink } from "../../adapters/store/link-commands"
import { selectLinkPreview, selectTranscript } from "../../adapters/store/selectors"
import { WorkspaceSourceError } from "../../application/ports"
import { servicesAt } from "../../model/companion"
import { fakeSource, testStore } from "../../testing"
import { ServicesView } from "../../../services/ui/services-view"
import { RunApp } from "./run-app"

const desktop = vi.hoisted(() => ({ opensPages: true }))
vi.mock("../link-preview/use-link-clicks", () => ({
  pagesOpenHere: () => desktop.opensPages,
}))

const sessionId = "c"
const shop: Service = {
  serviceId: "shop",
  name: "Shop",
  command: "pnpm dev",
  port: 3000,
  run: 1,
  state: "stopped",
  leftOver: false,
  startedAtMs: 1,
}

let host: HTMLDivElement
let root: Root
beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  vi.useFakeTimers()
  changeFeatures({ kind: "mode", mode: "advanced" })
  host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  stopFollowing()
  host.remove()
  vi.useRealTimers()
  vi.unstubAllGlobals()
  changeFeatures({ kind: "mode", mode: "simple" })
})

let stopFollowing = () => {}

const later = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms))

function Card() {
  const [app, setApp] = useState(notRunning)
  return (
    <>
      <RunApp sessionId={sessionId} app={app} setApp={setApp} />
      <i>{app.asks ? "asks" : ""}</i>
      <p>{app.trouble ? troubleWords(app.trouble) : ""}</p>
    </>
  )
}

async function shown(services: readonly Service[] | null, withView = false) {
  const here = {
    services,
    reads: 0,
    held: undefined as Promise<void> | undefined,
    started: [] as string[],
    why: undefined as ServiceRefusal | undefined,
  }
  const source: ServicesSource = {
    list: async () => {
      here.reads += 1
      return here.services
        ? { ok: true, value: here.services }
        : { ok: false, why: "unanswered" }
    },
    log: async () => ({ ok: false, why: "gone" }),
    find: async () => ({ ok: true, value: noServers }),
    act: async (_, serviceId) => {
      here.started.push(serviceId)
      await here.held
      if (here.why) return { ok: false, why: here.why }
      here.services = [{ ...shop, run: 2, state: "running" }]
      return { ok: true, value: undefined }
    },
  }
  const chats = fakeSource()
  const store = testStore(chats)
  const loading = store.dispatch(loadWorkspace())
  await later(0)
  await loading
  stopFollowing = store.dispatch(followWorkspace())
  store.dispatch(openSession({ sessionId }))
  const tools = toolChoices(sampleTools(), () => () => {})
  const again = async () => {
    await act(async () => {
      root.render(
        <Provider store={store}>
          <ToolsContext.Provider value={tools}>
            <ServicesContext.Provider value={source}>
              <Card />
              {withView ? (
                <ServicesView
                  source={source}
                  sessionId={sessionId}
                  at={servicesAt(
                    selectTranscript(store.getState(), sessionId)?.companions,
                  )}
                  onQuote={() => {}}
                />
              ) : null}
            </ServicesContext.Provider>
          </ToolsContext.Provider>
        </Provider>,
      )
    })
    await later(0)
  }
  await again()
  const sent = () =>
    (store.getState().workspace.outbox[sessionId] ?? []).flatMap(({ parts }) =>
      parts.flatMap((part) => (part.kind === "text" ? [part.text] : [])),
    )
  let pushes = 0
  const becomes = async (service: Partial<Service>) => {
    here.services = [{ ...shop, ...service }]
    const companion = {
      appId: null,
      view: "services",
      title: "Services",
      at: `${++pushes}`,
    }
    await act(async () => chats.setCompanion(sessionId, companion, "agent"))
    await later(0)
  }
  const opens = (url: string) => act(async () => store.dispatch(previewLink({ url })))
  return {
    chats,
    here,
    sent,
    again,
    becomes,
    opens,
    page: () => selectLinkPreview(store.getState()),
  }
}

const button = () => host.querySelector("button")
const words = () => host.querySelector("p")?.textContent
const press = () => act(async () => button()?.click())

it("[RUNAPP-001|test|not-in-simple-mode] shows nothing in Simple mode", async () => {
  await act(async () => changeFeatures({ kind: "mode", mode: "simple" }))
  await shown([shop])
  expect(button()).toBeNull()
})

it("[RUNAPP-001|test|not-before-it-is-known] waits for the services", async () => {
  const { here } = await shown(null)
  expect(button()).toBeNull()
  here.services = []
  await later(3_000)
  expect(button()?.textContent).toBe("Run app")
})

it("[RUNAPP-002|test|opens-beside-the-chat] opens what answers", async () => {
  const { here, page, sent } = await shown([{ ...shop, state: "answering" }])
  expect(button()?.textContent).toBe("Open app")
  await press()
  expect(page()).toMatchObject({ url: "http://localhost:3000/", sessionId })
  expect([here.started, sent()]).toEqual([[], []])
})

const waits = () => button()?.getAttribute("aria-disabled") === "true"

it("[RUNAPP-001|test|run-otherwise][RUNAPP-002|test|starts-and-opens] starts it, and opens it once", async () => {
  const { here, page, becomes } = await shown([shop])
  expect(button()?.textContent).toBe("Run app")
  await press()
  await press()
  expect(here.started).toEqual(["shop"])
  expect([button()?.textContent, waits()]).toEqual(["Starting…", true])
  expect(page()).toBeNull()
  await becomes({ run: 2, state: "answering" })
  const opened = page()
  expect(opened).toMatchObject({ url: "http://localhost:3000/", sessionId })
  expect([button()?.textContent, waits()]).toEqual(["Open app", false])
  await later(120_000)
  expect(page()).toBe(opened)
  expect(words()).toBe("")
})

it("[RUNAPP-002|test|waits-for-one-that-starts] opens it without starting another", async () => {
  const { here, page, sent, becomes } = await shown([{ ...shop, state: "running" }])
  await press()
  await becomes({ state: "answering" })
  expect(page()).toMatchObject({ url: "http://localhost:3000/" })
  expect([here.started, sent()]).toEqual([[], []])
})

it("[RUNAPP-002|test|asks-the-agent][RUNAPP-002|test|one-message-for-two-presses] sends one message to the chat", async () => {
  const { here, sent, page, again } = await shown([])
  await press()
  await press()
  await later(0)
  expect(sent()).toEqual(["Start this project’s app so I can open it."])
  expect(button()?.textContent).toBe("Asking…")
  expect([here.started, page()]).toEqual([[], null])
  await later(60_000)
  await act(async () => root.render(null))
  await again()
  await press()
  expect(sent()).toHaveLength(1)
  expect([button()?.textContent, waits()]).toEqual(["Asking…", true])
})

it("[RUNAPP-002|test|a-message-that-may-have-arrived] sends no second one", async () => {
  const { chats, sent } = await shown([])
  let lose = () => {}
  chats.send = () =>
    new Promise((_, refuse) => {
      lose = () => refuse(new WorkspaceSourceError("unavailable"))
    })
  await press()
  expect(host.querySelector("i")?.textContent).toBe("asks")
  await act(async () => lose())
  expect(host.querySelector("i")?.textContent).toBe("")
  await press()
  expect(sent()).toHaveLength(1)
  expect([button()?.textContent, waits()]).toEqual(["Asking…", true])
})

it("[RUNAPP-002|test|a-refused-message] can be asked again", async () => {
  const { chats, sent } = await shown([])
  chats.send = async () => {
    throw new WorkspaceSourceError("agent-not-configured")
  }
  await press()
  await later(0)
  expect([button()?.textContent, waits()]).toEqual(["Run app", false])
  await press()
  await later(0)
  expect(sent()).toHaveLength(2)
})

it("[RUNAPP-003|test|its-port-is-taken] asks for another port at once", async () => {
  const { here, sent } = await shown([shop])
  here.why = "port_taken"
  await press()
  await later(0)
  expect(sent()).toEqual([
    "Start this project’s app on another port than 3000 so I can open it.",
  ])
  expect(words()).toBe("")
})

it("[RUNAPP-003|test|did-not-start] says so, and the next press asks to repair it", async () => {
  const { here, sent, becomes } = await shown([shop])
  await press()
  await becomes({ run: 2, state: "failed" })
  expect(words()).toBe("The app didn’t start.")
  expect(button()?.textContent).toBe("Fix app")
  await press()
  await later(0)
  expect(here.started).toEqual(["shop"])
  expect(sent()).toEqual(["The app didn’t start. Look at its log and get it running."])
  expect(words()).toBe("")
})

it("[RUNAPP-002|test|nothing-starts-while-it-asks] holds a repair, also after the card came back", async () => {
  const { chats, here, sent, becomes, again } = await shown([shop])
  chats.send = () => new Promise(() => {})
  await press()
  await becomes({ run: 2, state: "failed" })
  await press()
  expect([button()?.textContent, waits()]).toEqual(["Asking…", true])
  await press()
  await act(async () => root.render(null))
  await again()
  await press()
  expect([button()?.textContent, waits()]).toEqual(["Asking…", true])
  expect(here.started).toEqual(["shop"])
  expect(sent()).toHaveLength(1)
})

it("[RUNAPP-002|test|started-from-the-list] knows what the list beside the chat does", async () => {
  const { here } = await shown([shop], true)
  expect(here.reads).toBe(1)
  let settle = () => {}
  here.held = new Promise((resolve) => {
    settle = resolve
  })
  const start = host.querySelector<HTMLElement>('[aria-label="Start Shop"]')
  await act(async () => start?.click())
  expect([button()?.textContent, waits()]).toEqual(["Starting…", true])
  await press()
  expect(here.started).toEqual(["shop"])
  await act(async () => settle())
  expect(waits()).toBe(false)
})

it("[RUNAPP-003|test|no-answer-in-a-minute][RUNAPP-003|test|a-late-answer] stops waiting, and takes it back when it answers", async () => {
  const { becomes, page } = await shown([shop])
  await press()
  await later(59_000)
  expect(waits()).toBe(true)
  await later(1_000)
  expect(words()).toBe("The app hasn’t answered yet.")
  expect(waits()).toBe(false)
  await becomes({ run: 2, state: "answering" })
  expect([button()?.textContent, words(), page()]).toEqual(["Open app", "", null])
})

it("[RUNAPP-002|test|in-a-browser] opens a tab only for a press", async () => {
  desktop.opensPages = false
  onTestFinished(() => void (desktop.opensPages = true))
  const tab = vi.spyOn(window, "open").mockReturnValue(null)
  onTestFinished(() => tab.mockRestore())
  const { page, becomes } = await shown([shop])
  await press()
  await becomes({ run: 2, state: "answering" })
  expect([button()?.textContent, waits(), page()]).toEqual(["Open app", false, null])
  expect(tab).not.toHaveBeenCalled()
  await press()
  expect(tab).toHaveBeenCalledExactlyOnceWith(
    "http://localhost:3000/",
    "_blank",
    "noreferrer",
  )
})

it("[RUNAPP-004|test|another-page-opened-since] leaves it there", async () => {
  const { page, opens, becomes } = await shown([shop])
  await press()
  await opens("https://notes.example/read")
  await becomes({ run: 2, state: "answering" })
  expect(page()?.url).toBe("https://notes.example/read")
  expect(button()?.textContent).toBe("Open app")
})
