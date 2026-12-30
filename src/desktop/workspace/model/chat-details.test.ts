import { describe, expect, it } from "vitest"
import {
  workspaceKeysSuspended,
  cardOpenOn,
  firstArtifactChoices,
  isHidden,
  noChatDetails,
  stepChatDetails,
  type ChatDetails,
} from "./chat-details"

function mulberry32(seed: number) {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

const panes = [1, 2, 3] as const
type PaneId = (typeof panes)[number]
type Phase = "closed" | "opening" | "open" | "closing"
type Kind = "decisions" | "changes"

interface Model {
  alive: readonly PaneId[]
  focus: PaneId | null
  card: Readonly<Record<PaneId, Phase>>
  view: { kind: Kind; session: PaneId } | null
  sideChat: boolean
  mode: "overview" | "guide" | "diff"
  hidden: boolean
  chosen: "unset" | "shown" | "hidden"
}

const shown = (phase: Phase) => phase === "opening" || phase === "open"
const resetView = {
  sideChat: false,
  mode: "overview",
  hidden: false,
  chosen: "unset",
} as const

function closeOthers(card: Model["card"], p: PaneId): Model["card"] {
  return Object.fromEntries(
    panes.map((q) => [q, q !== p && shown(card[q]) ? "closing" : card[q]]),
  ) as Model["card"]
}

function leave(m: Model, p: PaneId): Model {
  const alive = m.alive.filter((q) => q !== p)
  const view = m.view && m.view.session !== p ? m.view : null
  return {
    ...m,
    ...(view ? {} : resetView),
    alive,
    card: { ...m.card, [p]: "closed" },
    view,
    focus: m.focus !== p ? m.focus : (alive[0] ?? null),
  }
}

interface Step {
  name: string
  model: Model
  store: (state: ChatDetails) => ChatDetails
}

const keep =
  (alive: readonly number[], left: PaneId) =>
  (state: ChatDetails): ChatDetails =>
    stepChatDetails(state, { kind: "keep", panes: alive, left: [String(left)] })

function enabled(m: Model): Step[] {
  const steps: Step[] = []
  const add = (name: string, model: Model, store: Step["store"]) =>
    steps.push({ name, model, store })
  for (const p of panes) {
    const phase = m.card[p]
    if (!m.view && m.alive.includes(p))
      add(
        `Click(${p})`,
        {
          ...m,
          focus: p,
          card: shown(phase)
            ? { ...m.card, [p]: "closing" }
            : { ...closeOthers(m.card, p), [p]: "opening" },
        },
        (s) => stepChatDetails(s, { kind: "toggleCard", pane: p, instant: false }),
      )
    if (phase === "opening" || phase === "closing")
      add(
        `Settle(${p})`,
        {
          ...m,
          card: { ...m.card, [p]: phase === "opening" ? "open" : "closed" },
        },
        (s) => s,
      )
    if (!m.view && shown(phase))
      add(`Dismiss(${p})`, { ...m, card: { ...m.card, [p]: "closing" } }, (s) =>
        stepChatDetails(s, { kind: "closeCard" }),
      )
    if (!m.view && m.alive.includes(p))
      add(`FocusPane(${p})`, { ...m, focus: p }, (s) => s)
    if (m.alive.includes(p)) {
      const gone = leave(m, p)
      add(`SessionGone(${p})`, gone, keep(gone.alive, p))
    }
    for (const kind of ["decisions", "changes"] as const)
      if (!m.view && phase === "open")
        add(
          `OpenView(${p},${kind})`,
          {
            ...m,
            ...resetView,
            view: { kind, session: p },
            card: { 1: "closed", 2: "closed", 3: "closed" },
          },
          (s) =>
            stepChatDetails(s, {
              kind: "openView",
              view: { kind, sessionId: String(p) },
            }),
        )
  }
  const focus = m.focus
  if (focus && !m.view)
    add(
      "Key(toggleChatDetails)",
      {
        ...m,
        card: shown(m.card[focus])
          ? { ...m.card, [focus]: "closing" }
          : { ...closeOthers(m.card, focus), [focus]: "open" },
      },
      (s) => stepChatDetails(s, { kind: "toggleCard", pane: focus, instant: true }),
    )
  if (focus && !m.view) {
    const gone = leave(m, focus)
    add("Key(closePane)", gone, keep(gone.alive, focus))
  }
  const view = m.view
  if (view) {
    if (m.sideChat)
      add(
        "OpenFromSideChat",
        { ...m, ...resetView, view: { kind: "decisions", session: view.session } },
        (s) =>
          stepChatDetails(s, {
            kind: "openView",
            view: { kind: "decisions", sessionId: String(view.session) },
          }),
      )
    add("CloseView", { ...m, ...resetView, view: null }, (s) =>
      stepChatDetails(s, { kind: "closeView" }),
    )
    add("ToggleSideChat", { ...m, sideChat: !m.sideChat }, (s) =>
      stepChatDetails(s, { kind: "setSideChat", shown: !m.sideChat }),
    )
    if (view.kind === "changes")
      for (const mode of ["overview", "guide", "diff"] as const)
        if (mode !== m.mode)
          add(
            `SetMode(${mode})`,
            {
              ...m,
              mode,
              hidden:
                mode === "diff"
                  ? m.chosen === "unset"
                    ? true
                    : m.chosen === "hidden"
                  : m.hidden,
            },
            (s) => stepChatDetails(s, { kind: "setChangesMode", mode }),
          )
    if (m.mode === "diff")
      add(
        "ToggleSidebar",
        { ...m, hidden: !m.hidden, chosen: m.hidden ? "shown" : "hidden" },
        (s) => stepChatDetails(s, { kind: "setSidebarHidden", hidden: !m.hidden }),
      )
  }
  return steps
}

function agrees(m: Model, s: ChatDetails): string | null {
  const open = panes.filter((p) => shown(m.card[p]))
  if (open.length > 1) return "OneCard"
  if (m.view && panes.some((p) => m.card[p] !== "closed")) return "CardClosedInView"
  if (m.view && !m.alive.includes(m.view.session)) return "ViewHasSession"
  if ((s.card?.pane ?? null) !== (open[0] ?? null))
    return "the store's card is not the model's"
  if (workspaceKeysSuspended(s) !== (m.view !== null)) return "NoShortcutInView"
  if ((s.view?.kind ?? null) !== (m.view?.kind ?? null))
    return "the store's view kind differs"
  if ((s.view?.sessionId ?? null) !== (m.view ? String(m.view.session) : null))
    return "the store's view chat differs"
  if (s.view && s.view.sideChat !== m.sideChat) return "the side chat differs"
  if (s.view?.kind === "changes") {
    if (s.view.mode !== m.mode || s.view.chosen !== m.chosen)
      return "the changes mode differs"
    if (m.mode === "diff" && s.view.sidebarHidden !== m.hidden)
      return "FirstDiffHidden or ChoiceKept"
  }
  return null
}

describe("chat details (card and focus view, one per window)", () => {
  it("replays the model's actions in random order and agrees with it", () => {
    for (let seed = 1; seed <= 500; seed += 1) {
      const next = mulberry32(seed)
      let m: Model = {
        alive: panes,
        focus: 1,
        card: { 1: "closed", 2: "closed", 3: "closed" },
        view: null,
        ...resetView,
      }
      let s = noChatDetails
      const trail: string[] = []
      for (let at = 0; at < 80; at += 1) {
        const steps = enabled(m)
        if (steps.length === 0) break
        const step = steps[Math.floor(next() * steps.length)] as Step
        trail.push(step.name)
        m = step.model
        s = step.store(s)
        const broken = agrees(m, s)
        if (broken) throw new Error(`seed ${seed}: ${broken} after ${trail.join(" ")}`)
      }
    }
  })

  it("opens on one pane at a time, and the same press closes it", () => {
    let state = stepChatDetails(noChatDetails, {
      kind: "toggleCard",
      pane: 1,
      instant: false,
    })
    state = stepChatDetails(state, { kind: "toggleCard", pane: 2, instant: true })
    expect(cardOpenOn(state, 1)).toBeNull()
    expect(cardOpenOn(state, 2)).toEqual({ pane: 2, instant: true })
    state = stepChatDetails(state, { kind: "toggleCard", pane: 2, instant: true })
    expect(state.card).toBeNull()
  })

  it("closes the card when a view opens, and starts each view with the chat hidden", () => {
    let state = stepChatDetails(noChatDetails, {
      kind: "toggleCard",
      pane: 1,
      instant: false,
    })
    state = stepChatDetails(state, {
      kind: "openView",
      view: { kind: "outputs", sessionId: "s1", file: "f1" },
    })
    expect(state.card).toBeNull()
    expect(state.view).toEqual({
      kind: "outputs",
      sessionId: "s1",
      sideChat: false,
      sidebarHidden: false,
      tabs: { open: ["f1"], active: "f1" },
      artifact: firstArtifactChoices,
    })
  })

  it("opens an artifact with its chat beside it, and keeps its choices until another file is active", () => {
    let state = stepChatDetails(noChatDetails, {
      kind: "openView",
      view: {
        kind: "artifact",
        sessionId: "s1",
        gatewayId: "local",
        artifactId: "a1",
        choices: { mode: "editing" },
      },
    })
    expect(state.view).toMatchObject({
      kind: "artifact",
      artifactId: "a1",
      sideChat: true,
      artifact: { mode: "editing", outline: false, comments: false },
    })
    state = stepChatDetails(state, {
      kind: "setArtifactChoices",
      choices: { comments: true },
    })
    expect(state.view).toMatchObject({ artifact: { mode: "editing", comments: true } })
    const same = stepChatDetails(state, {
      kind: "setArtifactChoices",
      choices: { comments: true },
    })
    expect(same).toBe(state)

    state = stepChatDetails(noChatDetails, {
      kind: "openView",
      view: { kind: "outputs", sessionId: "s1", file: "f1" },
    })
    state = stepChatDetails(state, {
      kind: "setArtifactChoices",
      choices: { mode: "editing", comments: true, outline: true },
    })
    state = stepChatDetails(state, {
      kind: "setFileTabs",
      tabs: { open: ["f1"], active: "f1" },
    })
    expect(state.view).toMatchObject({ artifact: { mode: "editing", comments: true } })
    state = stepChatDetails(state, {
      kind: "setFileTabs",
      tabs: { open: ["f1", "f2"], active: "f2" },
    })
    expect(state.view).toMatchObject({
      artifact: { mode: "viewing", comments: false, outline: true },
    })
  })

  it("keeps a view's chat and sidebar choices until it closes", () => {
    let state = stepChatDetails(noChatDetails, {
      kind: "openView",
      view: { kind: "changes", sessionId: "s1" },
    })
    state = stepChatDetails(state, { kind: "setSideChat", shown: true })
    state = stepChatDetails(state, { kind: "setChangesMode", mode: "diff" })
    expect(state.view).toMatchObject({ sidebarHidden: true })
    state = stepChatDetails(state, { kind: "setSidebarHidden", hidden: false })
    state = stepChatDetails(state, { kind: "setChangesMode", mode: "guide" })
    state = stepChatDetails(state, { kind: "setChangesMode", mode: "diff" })
    expect(state.view).toMatchObject({ sideChat: true, sidebarHidden: false })
    state = stepChatDetails(state, { kind: "closeView" })
    expect(state).toEqual(noChatDetails)
  })

  it("keeps a view until its own chat leaves", () => {
    const open = stepChatDetails(noChatDetails, {
      kind: "openView",
      view: { kind: "decisions", sessionId: "s1" },
    })
    expect(stepChatDetails(open, { kind: "keep", panes: [], left: [] })).toBe(open)
    expect(stepChatDetails(open, { kind: "keep", panes: [], left: ["s2"] })).toBe(open)
    expect(stepChatDetails(open, { kind: "keep", panes: [], left: ["s1"] })).toEqual(
      noChatDetails,
    )
  })
})

it("[SIMVIEW-020|test|hidden] keeps what is hidden by chat, until it is opened or its chat is gone", () => {
  const phone = (sessionId: string) => ({
    sessionId,
    companion: { appId: null, view: "simulator" },
  })
  const hide = (state: ChatDetails, sessionId: string) =>
    stepChatDetails(state, { kind: "hideCompanion", hide: phone(sessionId) })
  const both = hide(hide(noChatDetails, "a"), "b")
  expect(hide(both, "a")).toBe(both)
  const after = stepChatDetails(both, {
    kind: "openView",
    view: { kind: "changes", sessionId: "a" },
  })
  expect(isHidden(after, phone("a"))).toBe(true)
  const opened = stepChatDetails(both, {
    kind: "openView",
    view: { kind: "companion", ...phone("a") },
  })
  expect([isHidden(opened, phone("a")), isHidden(opened, phone("b"))]).toEqual([
    false,
    true,
  ])
  const left = stepChatDetails(both, { kind: "keep", panes: [], left: ["b"] })
  expect(left.hidden).toEqual([phone("a")])
})
