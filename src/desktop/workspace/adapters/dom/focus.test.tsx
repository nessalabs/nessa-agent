// @vitest-environment jsdom
import { act, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react"
import { arrivalWaitingAttribute } from "./arrival"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it } from "vitest"
import {
  closePane,
  focusPane,
  loadWorkspace,
  newSession,
  openSession,
  openWidget,
  showContent,
} from "../store/commands"
import { shallowEqual } from "react-redux"
import { useWorkspaceSelector, useWorkspaceStore } from "../store/hooks"
import { workspaceActions } from "../store/slice"
import {
  selectFocusedPaneKey,
  selectShownSessionIds,
  selectWindowWidget,
} from "../store/selectors"
import { panesOf } from "../../../split-panes/model/pane-layout"
import { emptyTranscript, type Transcript } from "../../model/transcript"
import {
  controlledAnimationFrames,
  flushAnimationFrames,
  settle,
  testStore,
  type AnimationFrames,
} from "../../testing"
import { widgetBodyAttribute } from "../../../widgets"
import { marks } from "../../../split-panes"
import {
  focusBudgetMs,
  focusedPaneAttribute,
  panelWidgetAttribute,
  focusAfterPaint,
  focusInFront,
  retireHomeFocus,
  useFocusFollowsPane,
  type FocusClock,
} from "./focus"

function manualClock(): FocusClock & { time: number } {
  return {
    time: 0,
    now() {
      return this.time
    },
  }
}

const windowCode = { late: false, arrive: () => {} }

afterEach(() => {
  windowCode.late = false
})

function Page() {
  const [windowLoaded, setWindowLoaded] = useState(!windowCode.late)
  windowCode.arrive = () => setWindowLoaded(true)
  const root = useRef<HTMLDivElement>(null)
  const store = useWorkspaceStore()
  useFocusFollowsPane(store, root)
  const shown = useSyncExternalStore(store.subscribe, () =>
    selectShownSessionIds(store.getState()),
  )
  const panes = useSyncExternalStore(
    store.subscribe,
    () => store.getState().workspace.panes,
  )
  useLayoutEffect(() => {
    const apply = () => {
      const key = selectFocusedPaneKey(store.getState())
      root.current
        ?.querySelectorAll<HTMLElement>("[data-pane-key]")
        .forEach((article) => {
          if (article.getAttribute("data-pane-key") === String(key))
            article.setAttribute(focusedPaneAttribute, "")
          else article.removeAttribute(focusedPaneAttribute)
        })
    }
    apply()
    return store.subscribe(apply)
  }, [store, panes])
  const windowWidget = useWorkspaceSelector(selectWindowWidget)
  const asking = useWorkspaceSelector(
    (state) =>
      Object.values(state.workspace.transcripts)
        .filter((transcript) => transcript.approvals[0])
        .map((transcript) => transcript.sessionId),
    shallowEqual,
  )
  return (
    <div ref={root}>
      <button type="button" data-list-row>
        A row in a list
      </button>
      {windowWidget && windowLoaded ? (
        <section data-widget-window>
          <div
            {...{ [widgetBodyAttribute]: "" }}
            tabIndex={-1}
            aria-label="Window widget"
          />
        </section>
      ) : null}
      <div className="split-panes-grid" data-split-grid>
        {(panes ? panesOf(panes) : []).map((pane, index) => (
          <article key={pane.key} data-pane-key={pane.key}>
            {asking.includes(shown[index]) ? (
              <button type="button">Approve</button>
            ) : null}
            <form className="desktop-composer">
              <textarea data-composer-field aria-label={`Message ${pane.key}`} />
            </form>
          </article>
        ))}
      </div>
    </div>
  )
}

let root: Root
let host: HTMLDivElement
let animation: AnimationFrames

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  animation = controlledAnimationFrames()
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  animation.restore()
})

const frames = () => flushAnimationFrames(animation, act)
const caretIn = () => document.activeElement?.getAttribute("aria-label")

it("retires a home's field synchronously, with no pending focus frames", () => {
  const home = document.createElement("section")
  const field = document.createElement("textarea")
  field.setAttribute("data-composer-field", "")
  home.append(field)
  host.append(home)
  field.focus()
  const restore = retireHomeFocus(home, () => true)
  expect(document.activeElement).toBe(document.body)
  expect(animation.pending()).toBe(0)
  restore()
  expect(document.activeElement).toBe(field)
  expect(animation.pending()).toBe(0)
})

it.each(["outside", "modal", "stale"])("does not retire %s focus for a home", (cause) => {
  const home = document.createElement("section")
  const field = document.createElement("textarea")
  field.setAttribute("data-composer-field", "")
  host.append(home)
  if (cause === "modal") home.setAttribute("role", "dialog")
  ;(cause === "outside" ? host : home).append(field)
  field.focus()
  const restore = retireHomeFocus(home, () => cause !== "stale")
  expect(document.activeElement).toBe(field)
  restore()
  expect(document.activeElement).toBe(field)
})

it.each(["session", "home", "field", "other-focus", "inert", "modal"])(
  "does not restore a retired home after %s changes",
  (cause) => {
    const home = document.createElement("section")
    const field = document.createElement("textarea")
    field.setAttribute("data-composer-field", "")
    home.append(field)
    host.append(home)
    field.focus()
    let current = true
    const restore = retireHomeFocus(home, () => current)
    if (cause === "session") current = false
    if (cause === "home") home.remove()
    if (cause === "field") host.append(field)
    if (cause === "inert") home.setAttribute("inert", "")
    if (cause === "modal") home.setAttribute("role", "dialog")
    const other = document.createElement("button")
    host.append(other)
    if (cause === "other-focus") other.focus()
    const active = document.activeElement
    restore()
    expect(document.activeElement).toBe(active)
    expect(document.activeElement).not.toBe(field)
    expect(animation.pending()).toBe(0)
  },
)

async function page() {
  const store = testStore()
  await store.dispatch(loadWorkspace())
  await settle()
  await act(async () =>
    root.render(
      <Provider store={store}>
        <Page />
      </Provider>,
    ),
  )
  return store
}

it("puts the caret in the new pane's composer after a split, ⌘N and ⌘W", async () => {
  const store = await page()
  host.querySelector("textarea")?.focus()
  await act(async () => void store.dispatch(newSession({ beside: "right" })))
  await frames()
  const second = store.getState().workspace.panes?.focused
  expect(caretIn()).toBe(`Message ${second}`)
  await act(async () => void store.dispatch(focusPane({ pane: 1 })))
  await frames()
  expect(caretIn()).toBe("Message 1")
  await act(async () => void store.dispatch(closePane()))
  await frames()
  expect(caretIn()).toBe(`Message ${second}`)
})

it("follows a pane taking focus even from a list, and leaves a list walked in one pane alone", async () => {
  const store = await page()
  await act(async () => void store.dispatch(newSession({ beside: "right" })))
  await frames()
  const row = host.querySelector<HTMLElement>("[data-list-row]")
  row?.focus()
  await act(async () => void store.dispatch(openSession({ sessionId: "c" })))
  await frames()
  expect(document.activeElement).toBe(row)
  await act(async () => void store.dispatch(focusPane({ pane: 1 })))
  await frames()
  expect(caretIn()).toBe("Message 1")
})

it("picks the caret up when what held it in the pane goes away, as an answered approval", async () => {
  const store = await page()
  const asked = (approval: Transcript["approvals"][number] | null, revision: number) =>
    act(
      async () =>
        void store.dispatch(
          workspaceActions.updateReceived({
            update: {
              kind: "transcript",
              transcript: {
                ...emptyTranscript("a"),
                approvals: approval ? [approval] : [],
                revision,
              },
            },
          }),
        ),
    )
  await asked(
    {
      id: "ap",
      command: "ls",
      reason: "look",
      origin: { kind: "agent" },
      options: [],
      ask: "tool",
    },
    5,
  )
  host.querySelector<HTMLButtonElement>("[data-pane-key] button")?.focus()
  expect(document.activeElement?.textContent).toBe("Approve")
  await asked(null, 6)
  await frames()
  expect(caretIn()).toBe("Message 1")
})

it("leaves the caret in a dialog", async () => {
  const store = await page()
  const dialog = document.createElement("div")
  dialog.setAttribute("role", "dialog")
  const field = document.createElement("input")
  dialog.append(field)
  document.body.append(dialog)
  field.focus()
  await act(async () => void store.dispatch(newSession({ beside: "right" })))
  await frames()
  expect(document.activeElement).toBe(field)
  dialog.remove()
})

it("puts the caret in the focused pane's composer when the panes come back from the overview, by a command that changes nothing else", async () => {
  const store = await page()
  const focused = store.getState().workspace.panes?.focused
  await act(async () => void store.dispatch(showContent({ content: "agents" })))
  await frames()
  const row = host.querySelector<HTMLElement>("[data-list-row]")
  row?.focus()
  row?.remove()
  expect(document.activeElement).toBe(document.body)
  await act(async () => void store.dispatch(focusPane({ pane: focused ?? 1 })))
  await frames()
  expect(store.getState().workspace.content).toBe("panes")
  expect(caretIn()).toBe(`Message ${focused}`)
})

it("lets a newly found composer paint before focus and cancels the pending landing", async () => {
  host.innerHTML =
    '<div data-pane-focused><form class="desktop-composer"><textarea data-composer-field aria-label="New" /></form></div>'
  const stop = focusInFront(host)
  await act(async () => animation.runFrame())
  expect(caretIn()).not.toBe("New")
  stop()
  await frames()
  expect(caretIn()).not.toBe("New")
  focusInFront(host)
  await act(async () => animation.runFrame())
  expect(caretIn()).not.toBe("New")
  await act(async () => animation.runFrame())
  expect(caretIn()).toBe("New")
})

it("rechecks a replaced composer before landing the caret", async () => {
  host.innerHTML =
    '<div data-pane-focused><form class="desktop-composer"><textarea data-composer-field aria-label="Old" /></form></div>'
  const old = host.querySelector("textarea")
  const stop = focusInFront(host)
  await act(async () => animation.runFrame())
  host.innerHTML =
    '<div data-pane-focused><form class="desktop-composer"><textarea data-composer-field aria-label="Replacement" /></form></div>'
  await act(async () => animation.runFrame())
  expect(document.activeElement).not.toBe(old)
  expect(caretIn()).not.toBe("Replacement")
  await act(async () => animation.runFrame())
  expect(caretIn()).toBe("Replacement")
  stop()
})

it.each(["dialog", "list"])(
  "keeps %s focus taken during a pending composer landing",
  async (kind) => {
    host.innerHTML =
      '<div data-pane-focused><form class="desktop-composer"><textarea data-composer-field aria-label="Composer" /></form></div>'
    const stop = focusInFront(host)
    await act(async () => animation.runFrame())
    const destination = document.createElement("button")
    destination.textContent = "Keep focus"
    if (kind === "dialog") {
      const dialog = document.createElement("div")
      dialog.setAttribute("role", "dialog")
      dialog.append(destination)
      host.append(dialog)
    } else host.append(destination)
    destination.focus()
    await act(async () => animation.runFrame())
    expect(document.activeElement).toBe(destination)
    stop()
  },
)

it("keeps deliberate focus taken before the first target search", async () => {
  await act(async () =>
    root.render(
      <>
        <div data-pane-focused>
          <form className="desktop-composer">
            <textarea data-composer-field aria-label="Composer" />
          </form>
        </div>
        <button>List</button>
      </>,
    ),
  )
  const stop = focusInFront(host)
  try {
    host.querySelector("button")?.focus()
    await frames()
    expect(document.activeElement).toBe(host.querySelector("button"))
  } finally {
    stop()
  }
})

it("skips inert composers when choosing the target", async () => {
  await act(async () =>
    root.render(
      <div data-pane-focused>
        <div inert>
          <form className="desktop-composer">
            <textarea data-composer-field aria-label="Leaving" />
          </form>
        </div>
        <form className="desktop-composer">
          <textarea data-composer-field aria-label="Current" />
        </form>
      </div>,
    ),
  )
  const stop = focusInFront(host)
  try {
    await frames()
    expect(caretIn()).toBe("Current")
  } finally {
    stop()
  }
})

it("keeps looking through a flight longer than thirty frames", async () => {
  host.innerHTML =
    '<div data-pane-focused><form class="desktop-composer"><textarea data-composer-field aria-label="Ready" /></form></div>'
  const pane = host.firstElementChild as HTMLElement
  pane.setAttribute(marks.flying, "")
  const clock = manualClock()
  const stop = focusInFront(host, clock)
  try {
    for (let i = 0; i < 90; i++) {
      clock.time += 4
      await act(async () => animation.runFrame())
    }
    expect(caretIn()).not.toBe("Ready")
    pane.removeAttribute(marks.flying)
    clock.time += 4
    await act(async () => animation.runFrame())
    expect(caretIn()).not.toBe("Ready")
    clock.time += 4
    await act(async () => animation.runFrame())
    expect(caretIn()).toBe("Ready")
  } finally {
    stop()
  }
})

it("stops when the target keeps changing past the budget", async () => {
  host.innerHTML =
    '<div data-pane-focused><form class="desktop-composer"><textarea data-composer-field aria-label="A" /></form></div>'
  const form = host.querySelector("form")
  const clock = manualClock()
  let made = 0
  const stop = focusAfterPaint(() => {
    const next = document.createElement("textarea")
    next.setAttribute("data-composer-field", "")
    next.setAttribute("aria-label", `T${made++}`)
    form?.replaceChildren(next)
    return next
  }, clock)
  try {
    await act(async () => animation.runFrame())
    clock.time = focusBudgetMs
    await act(async () => animation.runFrame())
    expect(animation.pending()).toBe(0)
    expect(caretIn()).not.toBe("T0")
  } finally {
    stop()
  }
})

it("stops looking once the budget passes with no composer", async () => {
  host.innerHTML = '<div data-pane-focused><form class="desktop-composer"></form></div>'
  const clock = manualClock()
  const stop = focusInFront(host, clock)
  try {
    await act(async () => animation.runFrame())
    expect(animation.pending()).toBe(1)
    clock.time = focusBudgetMs
    await act(async () => animation.runFrame())
    expect(animation.pending()).toBe(0)
    const late = document.createElement("textarea")
    late.setAttribute("data-composer-field", "")
    late.setAttribute("aria-label", "Late")
    host.querySelector("form")?.append(late)
    await act(async () => animation.runFrame())
    expect(document.activeElement).not.toBe(late)
    expect(animation.pending()).toBe(0)
  } finally {
    stop()
  }
})

it.each([marks.flying, marks.measuring, arrivalWaitingAttribute])(
  "waits for %s to release before finding its field",
  async (attribute) => {
    host.innerHTML =
      '<div data-pane-focused><form class="desktop-composer"><textarea data-composer-field aria-label="Ready" /></form></div>'
    const pane = host.firstElementChild as HTMLElement
    pane.setAttribute(attribute, "")
    const stop = focusInFront(host)
    try {
      await act(async () => animation.runFrame())
      expect(caretIn()).not.toBe("Ready")
      pane.removeAttribute(attribute)
      await act(async () => animation.runFrame())
      expect(caretIn()).not.toBe("Ready")
      await act(async () => animation.runFrame())
      expect(caretIn()).toBe("Ready")
    } finally {
      stop()
    }
  },
)

it("waits for a window widget's body rather than focusing the pane beneath it", async () => {
  await act(async () =>
    root.render(
      <>
        <div data-pane-focused>
          <form className="desktop-composer">
            <textarea data-composer-field aria-label="Covered" />
          </form>
        </div>
        <section data-widget-window />
      </>,
    ),
  )
  const stop = focusInFront(host)
  try {
    await act(async () => animation.runFrame())
    await act(async () => animation.runFrame())
    expect(caretIn()).not.toBe("Covered")
    const body = document.createElement("div")
    body.setAttribute(widgetBodyAttribute, "")
    body.tabIndex = -1
    host.querySelector("section")?.append(body)
    await act(async () => animation.runFrame())
    await act(async () => animation.runFrame())
    expect(document.activeElement).toBe(body)
  } finally {
    stop()
  }
})

const widgetWindow = {
  widget: { plugin: "test", id: "window" },
  place: "window",
} as const

const runFrames = async (count: number) => {
  for (let frame = 0; frame < count; frame++) await act(async () => animation.runFrame())
}

it("puts the caret in a widget's window once its code has loaded", async () => {
  windowCode.late = true
  const store = await page()
  const row = host.querySelector<HTMLElement>("[data-list-row]")
  await act(async () => row?.focus())
  await act(async () => store.dispatch(openWidget(widgetWindow)))
  await runFrames(4)
  expect(document.activeElement).toBe(row)
  await act(async () => windowCode.arrive())
  await runFrames(2)
  expect(caretIn()).toBe("Window widget")
})

it("puts the caret in a widget's window after the dialog that was open when it loaded", async () => {
  windowCode.late = true
  const store = await page()
  const row = host.querySelector<HTMLElement>("[data-list-row]")
  await act(async () => row?.focus())
  await act(async () => store.dispatch(openWidget(widgetWindow)))
  await runFrames(4)
  const dialog = document.createElement("div")
  dialog.setAttribute("role", "dialog")
  dialog.setAttribute("aria-modal", "true")
  dialog.innerHTML = "<input />"
  document.body.append(dialog)
  await act(async () => dialog.querySelector("input")?.focus())
  await act(async () => windowCode.arrive())
  await runFrames(2)
  expect(document.activeElement).toBe(dialog.querySelector("input"))
  dialog.remove()
  await act(async () => row?.focus())
  await runFrames(2)
  expect(caretIn()).toBe("Window widget")
})

it("leaves the caret where the person took it while a widget's window loads", async () => {
  windowCode.late = true
  const store = await page()
  await act(async () => store.dispatch(openWidget(widgetWindow)))
  await runFrames(4)
  const row = host.querySelector<HTMLElement>("[data-list-row]")
  await act(async () => row?.focus())
  await act(async () => windowCode.arrive())
  await runFrames(2)
  expect(document.activeElement).toBe(row)
})

it("gives the panel the caret when it is asked for right after a widget's window", async () => {
  windowCode.late = true
  const store = await page()
  const panel = document.createElement("aside")
  panel.setAttribute(panelWidgetAttribute, "")
  panel.setAttribute("inert", "")
  panel.innerHTML = `<div ${widgetBodyAttribute} tabindex="-1" aria-label="Panel widget"></div>`
  host.firstElementChild?.append(panel)
  await act(async () => {
    store.dispatch(openWidget(widgetWindow))
    store.dispatch(
      openWidget({ widget: { plugin: "test", id: "panel" }, place: "panel" }),
    )
  })
  await runFrames(1)
  await act(async () => windowCode.arrive())
  panel.removeAttribute("inert")
  await runFrames(3)
  expect(caretIn()).toBe("Panel widget")
})

async function queueSettlement(store: ReturnType<typeof testStore>, cause: string) {
  if (cause === "widget") {
    await act(async () =>
      store.dispatch(
        openWidget({ widget: { plugin: "test", id: "window" }, place: "window" }),
      ),
    )
  } else if (cause.startsWith("overview")) {
    await act(async () => store.dispatch(showContent({ content: "agents" })))
    await act(async () => store.dispatch(showContent({ content: "panes" })))
    if (cause === "overview-between") await act(async () => animation.runFrame())
  } else {
    await act(async () => void store.dispatch(newSession({ beside: "right" })))
  }
}

it.each(["pane", "widget", "overview-before", "overview-between"])(
  "retires queued %s settlement when its workspace unmounts",
  async (cause) => {
    const store = await page()
    await queueSettlement(store, cause)
    expect(animation.pending()).toBeGreaterThan(0)
    await act(async () => root.render(null))
    expect(animation.pending()).toBe(0)
    await act(async () => animation.runFrame())
    expect(animation.pending()).toBe(0)
    expect(document.activeElement).toBe(document.body)
  },
)

function recordedRequests() {
  const request = window.requestAnimationFrame
  const callbacks: FrameRequestCallback[] = []
  window.requestAnimationFrame = (callback) => {
    callbacks.push(callback)
    return request(callback)
  }
  return {
    callbacks,
    restore: () => {
      window.requestAnimationFrame = request
    },
  }
}

it.each(["pane", "widget", "overview-before", "overview-between"])(
  "declines a cancelled %s callback delivered after cleanup",
  async (cause) => {
    const store = await page()
    const requests = recordedRequests()
    try {
      await queueSettlement(store, cause)
      const retired = requests.callbacks.at(-1)
      expect(retired).toBeDefined()
      await act(async () => root.render(null))
      await act(async () => retired?.(performance.now()))
      expect(animation.pending()).toBe(0)
      expect(document.activeElement).toBe(document.body)
    } finally {
      requests.restore()
    }
  },
)

it("retires the previous store's settlement while its replacement keeps focus ownership", async () => {
  const previous = await page()
  const requests = recordedRequests()
  try {
    await queueSettlement(previous, "pane")
    const retired = requests.callbacks.at(-1)
    expect(retired).toBeDefined()
    const current = testStore()
    await current.dispatch(loadWorkspace())
    await settle()
    await act(async () =>
      root.render(
        <Provider store={current}>
          <Page />
        </Provider>,
      ),
    )
    expect(animation.pending()).toBe(0)
    await act(async () => retired?.(performance.now()))
    expect(animation.pending()).toBe(0)
    await queueSettlement(current, "pane")
    await frames()
    expect(caretIn()).toBe(`Message ${current.getState().workspace.panes?.focused}`)
  } finally {
    requests.restore()
  }
})

it.each(["pane", "widget", "overview-before"])(
  "keeps the mounted %s settlement order before target paint",
  async (cause) => {
    const store = await page()
    await queueSettlement(store, cause)
    const focused = store.getState().workspace.panes?.focused
    const destination = cause === "widget" ? "Window widget" : `Message ${focused}`
    const settlementFrames = cause === "overview-before" ? 2 : 1
    for (let frame = 0; frame < settlementFrames; frame++) {
      await act(async () => animation.runFrame())
      expect(caretIn()).not.toBe(destination)
    }
    await act(async () => animation.runFrame())
    expect(caretIn()).not.toBe(destination)
    await act(async () => animation.runFrame())
    expect(caretIn()).toBe(destination)
  },
)
