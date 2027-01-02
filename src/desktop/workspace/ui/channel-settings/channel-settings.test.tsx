// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it } from "vitest"
import { makeDesktopStore } from "../../../store"
import { createQuestionFlights } from "../../application/question-flights"
import { ChannelCreationError, type ChannelSource } from "../../application/ports"
import type { Channel } from "../../model/workspace-index"
import { fixtureCatalog } from "../../adapters/in-memory/fixture-catalog"
import {
  LOCAL_GATEWAY_ID,
  qualifyEntityId,
  type CloudBoxMetadata,
  type GatewayConnectionState,
} from "../../model/gateway-id"
import { loadWorkspace } from "../../adapters/store/commands"
import { workspaceActions } from "../../adapters/store/slice"
import {
  fakeSource,
  keptFilter,
  roomyGrid,
  settle,
  testIndex,
  silentChatActs,
} from "../../testing"
import type { WorktreeSettingsGateway } from "../../../settings/adapters/worktree-settings-gateway"
import { sampleWorktrees } from "../../../settings/adapters/sample-worktrees"
import type { Worktree } from "../../../settings/model/worktree-list"
import {
  WorktreesOfContext,
  type WorktreesOf,
} from "../../../settings/ui/environments-provider"
import { selectFocusedSessionId } from "../../adapters/store/selectors"
import { ChannelSettingsHost } from "./channel-settings"
import ChannelSettingsSheet from "./channel-settings-sheet"
import { changeFeatures } from "../../../app-mode"
import {
  workSteps,
  type StepAgent,
  type StepChange,
  type StepPick,
} from "../../model/step-agents"

let root: Root
let host: HTMLDivElement
beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  changeFeatures({ kind: "preset", id: "everything" })
  changeFeatures({ kind: "mode", mode: "simple" })
})

const steps: readonly StepAgent[] = workSteps.map((step) => {
  const suggested: StepPick = step.endsWith("review")
    ? { model: { provider: "openai", modelId: "gpt-5.6-sol" }, level: "medium" }
    : { model: { provider: "anthropic", modelId: "claude-opus-5" }, level: "high" }
  return { step, suggested, used: suggested }
})

const row = (step: string) => {
  const found = document.querySelector<HTMLElement>(`[data-step-agent="${step}"]`)
  if (!found) throw new Error(`no ${step}`)
  return found
}
const trigger = (step: string) => {
  const found = row(step).querySelector<HTMLButtonElement>(
    '[data-slot="model-level-picker-trigger"]',
  )
  if (!found) throw new Error(`no picker for ${step}`)
  return found
}
const press = async (target: HTMLElement | null | undefined) => {
  if (!target) throw new Error("nothing to press")
  await act(async () => target.click())
  await act(settle)
}

async function sheetShown(
  channels: Partial<ChannelSource>,
  change: Partial<Channel> = {},
  worktrees?: WorktreeSettingsGateway | WorktreesOf,
  onClose = () => {},
  listed = testIndex(),
) {
  const channel = { ...listed.channels[0], ...change } as Channel
  const index = { ...listed, channels: [channel, ...listed.channels.slice(1)] }
  let next = 0
  const store = makeDesktopStore({
    workspace: fakeSource(index),
    now: () => 1000,
    newId: () => `id-${++next}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    chatActs: silentChatActs,
    channels: {
      create: () => Promise.reject(new Error("unused")),
      ...channels,
    },
  })
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(
    workspaceActions.catalogListed({
      gatewayId: LOCAL_GATEWAY_ID,
      catalog: fixtureCatalog,
    }),
  )
  const worktreesOf = typeof worktrees === "object" ? () => worktrees : worktrees
  await act(async () => {
    root.render(
      <Provider store={store}>
        <WorktreesOfContext.Provider value={worktreesOf}>
          <ChannelSettingsSheet
            channelId={channel.id}
            name={channel.name}
            home={null}
            onClose={onClose}
            onClosed={() => {}}
          />
        </WorktreesOfContext.Provider>
      </Provider>,
    )
  })
  await act(settle)
  return { ...channel, store }
}
const worktree = (chat: string, stands: Worktree["stands"], project = "/code/web") => ({
  sessionId: chat,
  project,
  branch: `nessa/${chat}`,
  folder: `/own/${chat}`,
  stands,
})
const tab = (page: string) =>
  document.querySelector<HTMLElement>(`[data-channel-settings-tab="${page}"]`)

it("[WHODOES-010|component|advanced-only] lists who does what only while its feature is on", async () => {
  await sheetShown({ stepAgents: async () => steps })
  expect(tab("steps")).toBeNull()
  await act(async () => changeFeatures({ kind: "mode", mode: "advanced" }))
  await press(tab("steps"))
  expect(
    [...document.querySelectorAll("[data-step-agent]")].map((each) =>
      each.getAttribute("data-step-agent"),
    ),
  ).toEqual([...workSteps])
  await act(async () => changeFeatures({ kind: "feature", id: "step-agents", on: false }))
  expect(tab("steps")).toBeNull()
  expect(tab("general")?.getAttribute("aria-selected")).toBe("true")
})

it("[PROJWT-002|component|only-while-on] lists worktrees only while that feature is on", async () => {
  await sheetShown({}, { folder: "/code/web" }, sampleWorktrees([]))
  expect(tab("worktrees")).toBeNull()
  await act(async () => changeFeatures({ kind: "mode", mode: "advanced" }))
  await press(tab("worktrees"))
  expect(document.querySelector("[data-project-worktrees]")?.textContent).toContain(
    "None yet",
  )
  await act(async () =>
    changeFeatures({ kind: "feature", id: "own-worktree", on: false }),
  )
  expect(tab("worktrees")).toBeNull()
  expect(tab("general")?.getAttribute("aria-selected")).toBe("true")
  await act(async () => changeFeatures({ kind: "preset", id: "coding" }))
  expect(tab("worktrees")).not.toBeNull()
})

it("[PROJWT-003|component|opens-the-chat] names the chat, opens it and closes the settings", async () => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  const listed = testIndex()
  const chat = listed.sessions.find(
    ({ channelId }) => channelId === listed.channels[0]?.id,
  )
  if (!chat) throw new Error("no chat")
  let closed = 0
  const { store } = await sheetShown(
    {},
    { folder: "/code/web" },
    sampleWorktrees([
      worktree(chat.id, "used"),
      worktree("unlisted", "used"),
      worktree("elsewhere", "used", "/code/api"),
    ]),
    () => {
      closed += 1
    },
  )
  await press(tab("worktrees"))
  const used = (id: string) =>
    document.querySelector<HTMLElement>(`[data-worktree-used="${id}"]`)
  expect(used(chat.id)?.textContent).toContain(chat.title)
  expect(used(chat.id)?.textContent).toContain(`nessa/${chat.id}`)
  expect(used("unlisted")?.textContent).toContain("nessa/unlisted")
  expect(used("unlisted")?.querySelector("button")).toBeNull()
  expect(used("elsewhere")).toBeNull()
  await press(used(chat.id)?.querySelector("button"))
  expect(closed).toBe(1)
  expect(selectFocusedSessionId(store.getState())).toBe(chat.id)
})

it("[PROJWT-004|component|remove-and-bring-back] removes a kept one and brings it back", async () => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  await sheetShown(
    {},
    { folder: "/code/web" },
    sampleWorktrees([worktree("old", "kept")]),
  )
  await press(tab("worktrees"))
  const button = (name: string) =>
    document.querySelector<HTMLButtonElement>(`button[aria-label="${name}"]`)
  await press(button("Remove nessa/old"))
  expect(button("Remove nessa/old")).toBeNull()
  expect(document.activeElement).toBe(button("Bring back nessa/old"))
  await press(button("Bring back nessa/old"))
  expect(button("Remove nessa/old")).not.toBeNull()
})

it("[PROJWT-005|component|unread] says when they can't be read, and reads them again", async () => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  let refuses = true
  const gateway = sampleWorktrees([worktree("old", "kept")])
  await sheetShown(
    {},
    { folder: "/code/web" },
    {
      ...gateway,
      worktrees: async () => {
        if (refuses) throw new Error("away")
        return gateway.worktrees()
      },
    },
  )
  await press(tab("worktrees"))
  const page = () => document.querySelector<HTMLElement>("[data-project-worktrees]")
  expect(page()?.textContent).toContain("Couldn’t read the worktrees.")
  refuses = false
  await press(page()?.querySelector("button"))
  expect(page()?.textContent).toContain("nessa/old")
})

it("[PROJWT-005|component|reads-again-in-front] reads again when the window comes to the front", async () => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  let held: Worktree[] = []
  const gateway = {
    ...sampleWorktrees([]),
    worktrees: async () => ({ all: held, areMore: false }),
  }
  await sheetShown({}, { folder: "/code/web" }, gateway)
  await press(tab("worktrees"))
  const page = () => document.querySelector("[data-project-worktrees]")?.textContent
  expect(page()).toContain("None yet")
  held = [worktree("new", "used")]
  await act(async () => window.dispatchEvent(new Event("focus")))
  await act(settle)
  expect(page()).toContain("nessa/new")
})

const BOX = "remote_box"
const boxAt = (
  status: GatewayConnectionState,
  isOrganization = false,
  cloudBox?: CloudBoxMetadata,
) =>
  workspaceActions.gatewaysUpdated({
    gateways: [
      {
        gatewayId: BOX,
        label: "Boat",
        url: "wss://boat.example",
        isLocal: false,
        status,
        isOrganization,
        ...(cloudBox ? { cloudBox } : {}),
        updatedAtMs: 1,
      },
    ],
  })

it("[PROJWT-006|component|every-computer] lists those on each computer, and follows one that goes away", async () => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  const listed = testIndex()
  const [first] = listed.sessions.filter(
    ({ channelId }) => channelId === listed.channels[0]?.id,
  )
  if (!first) throw new Error("no chat")
  const away = { ...first, id: qualifyEntityId(BOX, "away"), title: "Chat on Boat" }
  const project = first.channelId
  const { store } = await sheetShown(
    {},
    {
      folder: "/code/web",
      places: {
        home: project,
        on: { [LOCAL_GATEWAY_ID]: project, [BOX]: qualifyEntityId(BOX, "twin") },
        folders: { [BOX]: "/work/web" },
      },
    },
    (id) =>
      sampleWorktrees(
        id === BOX
          ? [worktree("away", "used", "/other"), worktree("old", "kept", "/work/web")]
          : [worktree("near", "kept")],
      ),
    undefined,
    { ...listed, sessions: [...listed.sessions, away] },
  )
  await press(tab("worktrees"))
  const page = () => document.querySelector("[data-project-worktrees]")?.textContent
  expect(page()).toContain("nessa/near")
  expect(page()).not.toContain("nessa/old")
  await act(async () => store.dispatch(boxAt("connected")))
  await act(settle)
  expect(page()).toContain("In use on Boat")
  expect(page()).toContain("Chat on Boat")
  expect(page()).toContain("nessa/old")
  await act(async () => store.dispatch(boxAt("disconnected")))
  expect(page()).toContain("Offline.")
  expect(page()).not.toContain("nessa/old")
  await act(async () => store.dispatch(boxAt("connected")))
  await act(settle)
  await press(document.querySelector<HTMLElement>(`[data-worktree-used="away"] button`))
  expect(selectFocusedSessionId(store.getState())).toBe(away.id)
})

it("[PROJWT-006|component|a-moved-chat] opens a chat moved to a cloud box under the name it always had", async () => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  const listed = testIndex()
  const chat = listed.sessions.find(
    ({ channelId }) => channelId === listed.channels[0]?.id,
  )
  if (!chat) throw new Error("no chat")
  const { store } = await sheetShown(
    {},
    { folder: "/code/web", chatFolders: [qualifyEntityId(BOX, "its-folder")] },
    (id) => sampleWorktrees(id === BOX ? [worktree(chat.id, "used", "/other")] : []),
    undefined,
    listed,
  )
  await act(async () => {
    store.dispatch(boxAt("connected", false, { boxId: "box-1", cloud: "boat" }))
    store.dispatch(
      workspaceActions.chatPlacesHeard({
        places: [
          {
            sessionId: chat.id,
            work: "there",
            boxId: "box-1",
            trouble: null,
            told: null,
          },
        ],
      }),
    )
  })
  await press(tab("worktrees"))
  const used = document.querySelector<HTMLElement>(`[data-worktree-used="${chat.id}"]`)
  expect(used?.textContent).toContain(chat.title)
  await press(used?.querySelector("button"))
  expect(selectFocusedSessionId(store.getState())).toBe(chat.id)
})

it("[PROJWT-002|component|none-on-a-team-server] has no such page for a project on a team's server", async () => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  const { store } = await sheetShown(
    {},
    { id: qualifyEntityId(BOX, "team"), gatewayId: BOX },
    sampleWorktrees([]),
  )
  await act(async () => store.dispatch(boxAt("connected")))
  expect(tab("worktrees")).not.toBeNull()
  await act(async () => store.dispatch(boxAt("connected", true)))
  expect(tab("worktrees")).toBeNull()
})

const branchesSwitch = () =>
  document.querySelector<HTMLElement>('[data-thread-branches] [role="switch"]')

it("[THREADBRANCH-006|test|the-switch] switches new branches off for a project, and says when it could not", async () => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  const asked: boolean[] = []
  let refuses = false
  const listed = testIndex().channels[0] as Channel
  await sheetShown(
    {
      setOwnBranches: async (_channelId, on) => {
        asked.push(on)
        if (refuses) throw new ChannelCreationError("unavailable")
        return { ...listed, ownBranches: on }
      },
    },
    { ownBranches: true },
  )
  expect(branchesSwitch()?.getAttribute("aria-checked")).toBe("true")
  refuses = true
  await press(branchesSwitch())
  expect(branchesSwitch()?.getAttribute("aria-checked")).toBe("true")
  expect(document.querySelector('[role="alert"]')?.textContent).toContain("Try again")
  refuses = false
  await press(branchesSwitch())
  expect(document.querySelector('[role="alert"]')).toBeNull()
  expect(asked).toEqual([false, false])
})

it("[THREADBRANCH-006|test|simple-mode-has-none] says nothing of branches in Simple mode", async () => {
  await sheetShown({}, { ownBranches: true })
  expect(branchesSwitch()).toBeNull()
})

it("[MACC-008|component|a-team-project-offers-no-model] leaves a team project's models to its profiles", async () => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  const defaults = {
    model: { provider: "openai", modelId: "gpt-5.6-sol" },
    access: "ask",
  } as const
  const shown = () => ({
    model: document.querySelector("[data-channel-model]") !== null,
    steps: tab("steps") !== null,
  })
  await sheetShown({ stepAgents: async () => steps }, { defaults })
  expect(shown()).toEqual({ model: true, steps: true })
  await act(async () => root.unmount())
  root = createRoot(host)
  await sheetShown(
    { stepAgents: async () => steps },
    { defaults, owner: { kind: "group", id: "team" } },
  )
  expect(shown()).toEqual({ model: false, steps: false })
})

it("[WHODOES-010|component|pick-and-go-back] saves a pick and goes back to the suggestion", async () => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  let kept = steps
  const asked: StepChange[] = []
  await sheetShown({
    stepAgents: async () => kept,
    setStepAgents: async (_id, change) => {
      asked.push(change)
      kept = kept.map(({ picked: _picked, ...each }) => {
        const own = change.steps.includes(each.step) ? change.pick : _picked
        return own
          ? { ...each, picked: own, used: own }
          : { ...each, used: each.suggested }
      })
      return kept
    },
  })
  await press(tab("steps"))
  const page = document.querySelector("[data-step-agents]")
  expect(page?.getAttribute("data-picked")).toBe("0")
  const before = trigger("work").textContent
  await press(trigger("work"))
  const option = [...document.querySelectorAll<HTMLElement>('[role="option"]')].find(
    (each) => each.getAttribute("aria-selected") !== "true",
  )
  await press(option)
  expect(asked).toHaveLength(1)
  expect(asked[0]?.steps).toEqual(["work"])
  expect(trigger("work").textContent).not.toBe(before)
  expect(page?.getAttribute("data-picked")).toBe("1")
  await press(document.querySelector<HTMLElement>("[data-step-agents-suggested]"))
  expect(asked[1]).toEqual({ steps: ["work"] })
  expect(trigger("work").textContent).toBe(before)
  expect(page?.getAttribute("data-picked")).toBe("0")
})

it("[WHODOES-010|component|refused-pick] says why a pick wasn't saved, and shows what is", async () => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  await sheetShown({
    stepAgents: async () => steps,
    setStepAgents: () => Promise.reject(new ChannelCreationError("not_allowed")),
  })
  await press(tab("steps"))
  const before = trigger("docs").textContent
  await press(trigger("docs"))
  await press(
    [...document.querySelectorAll<HTMLElement>('[role="option"]')].find(
      (each) => each.getAttribute("aria-selected") !== "true",
    ),
  )
  expect(document.querySelector("[data-step-agents] [role=alert]")?.textContent).toBe(
    "You can’t change this project.",
  )
  expect(trigger("docs").textContent).toBe(before)
})

it("[WHODOES-010|component|another-page-while-saving] keeps a pick and its refusal while another page is open", async () => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  let refuse = (_error: Error) => {}
  await sheetShown({
    stepAgents: async () => steps,
    setStepAgents: () => new Promise((_, reject) => (refuse = reject)),
  })
  await press(tab("steps"))
  const before = trigger("work").textContent
  await press(trigger("work"))
  await press(
    [...document.querySelectorAll<HTMLElement>('[role="option"]')].find(
      (each) => each.getAttribute("aria-selected") !== "true",
    ),
  )
  const picked = trigger("work").textContent
  expect(picked).not.toBe(before)
  await press(tab("general"))
  await press(tab("steps"))
  expect(trigger("work").textContent).toBe(picked)
  await press(tab("general"))
  await act(async () => refuse(new ChannelCreationError("not_allowed")))
  await press(tab("steps"))
  expect(trigger("work").textContent).toBe(before)
  expect(document.querySelector("[data-step-agents] [role=alert]")).not.toBeNull()
})

it("[WHODOES-010|component|unread] offers to read again when the agents can't be read", async () => {
  changeFeatures({ kind: "mode", mode: "advanced" })
  let answers = 0
  await sheetShown({
    stepAgents: () => {
      answers += 1
      return answers === 1
        ? Promise.reject(new ChannelCreationError("unavailable"))
        : Promise.resolve(steps)
    },
  })
  await press(tab("steps"))
  await press(
    [...document.querySelectorAll<HTMLElement>("button")].find(
      (each) => each.textContent === "Try again",
    ),
  )
  expect(document.querySelectorAll("[data-step-agent]")).toHaveLength(workSteps.length)
})

it("clears the host request when its channel disappears from the workspace", async () => {
  const initial = testIndex()
  const target = initial.channels[0] as Channel
  let next = 0
  const store = makeDesktopStore({
    workspace: fakeSource(initial),
    now: () => 1000,
    newId: () => `id-${++next}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    chatActs: silentChatActs,
  })
  await store.dispatch(loadWorkspace())
  await settle()
  let closed = 0
  await act(async () => {
    root.render(
      <Provider store={store}>
        <ChannelSettingsHost
          request={{ opening: 1, channelId: target.id }}
          onClose={() => {
            closed += 1
          }}
        />
      </Provider>,
    )
  })
  expect(closed).toBe(0)
  await act(async () => {
    store.dispatch(
      workspaceActions.indexLoaded({
        index: {
          ...initial,
          channels: initial.channels.filter((each) => each.id !== target.id),
        },
        draftId: "draft-after-removal",
        read: "read-after-removal",
      }),
    )
  })
  expect(closed).toBe(1)
})
