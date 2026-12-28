// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../../clock"
import { sampleMachineFolders } from "../../../folder-picker/testing"
import { MachineFoldersContext } from "../../../folder-picker/ui/machine-folders-context"
import { makeDesktopStore } from "../../../store"
import type { ChannelSource } from "../../application/ports"
import { createQuestionFlights } from "../../application/question-flights"
import { workspaceActions } from "../../adapters/store/slice"
import { fakeSource, keptFilter, roomyGrid, settle } from "../../testing"
import { NewChannelHost } from "./new-channel-host"

let root: Root
beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  Element.prototype.scrollIntoView = () => {}
})
afterEach(async () => {
  await act(async () => root.unmount())
  document.body.replaceChildren()
})

const find = (selector: string, text: string) =>
  [...document.querySelectorAll<HTMLElement>(selector)].find(
    (each) => each.textContent === text,
  )
async function seen(selector: string, text: string): Promise<HTMLElement> {
  await vi.waitFor(async () => {
    await act(settle)
    expect(find(selector, text)).toBeDefined()
  })
  return find(selector, text) as HTMLElement
}
const click = async (selector: string, text: string) => {
  const found = await seen(selector, text)
  await act(async () => found.click())
  await act(settle)
}
const press = async (text: string) => {
  const row = await seen('[role="option"]', text)
  await act(async () =>
    row.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true, button: 0 })),
  )
  await act(settle)
}
const works = () => document.querySelector(".new-project-where b")?.textContent

async function opened(gatewayId?: string, isOrganization = false) {
  const source = sampleMachineFolders()
  const list = vi.spyOn(source, "list")
  let next = 0
  const store = makeDesktopStore({
    workspace: fakeSource(),
    now: () => 1000,
    newId: () => `id-${++next}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    channels: {} as ChannelSource,
  })
  store.dispatch(
    workspaceActions.gatewaysUpdated({
      gateways: [
        {
          gatewayId: "ssh",
          label: "Studio",
          url: "ws://127.0.0.1:4000/",
          isLocal: false,
          status: "connected",
          isOrganization,
          updatedAtMs: 0,
        },
      ],
    }),
  )
  root = createRoot(document.body.appendChild(document.createElement("div")))
  await act(async () =>
    root.render(
      <Provider store={store}>
        <MachineFoldersContext.Provider value={source}>
          <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
            <NewChannelHost />
          </ClockProvider>
        </MachineFoldersContext.Provider>
      </Provider>,
    ),
  )
  await act(async () => {
    store.dispatch(
      workspaceActions.channelCreationOpened({
        opening: "opening",
        model: { provider: "anthropic", modelId: "model" },
        gatewayId,
      }),
    )
  })
  await vi.waitFor(async () => {
    await act(settle)
    expect(document.querySelector(".new-project")).not.toBeNull()
  })
  return { store, list }
}

describe("where a new project's agents work", () => {
  it("[APPPICK-009|unit|new-project] takes the folder that was chosen, and keeps it when choosing is called off", async () => {
    const { store } = await opened()
    expect(works()).toBe("a new folder")
    await click("button", "Choose a folder")
    await press("Desktop")
    await click("button", "Choose")
    expect(works()).toBe("Desktop")
    expect(store.getState().workspace.channelCreation?.draft.folder).toBe(
      "/Users/saurav/Desktop",
    )
    await click("button", "Change")
    await click("[data-folder-window] button", "Cancel")
    expect(works()).toBe("Desktop")
    expect(document.querySelector(".new-project")).not.toBeNull()
  })

  it("[APPPICK-009|unit|its-computer] shows the folders of the computer the project is on, and no other", async () => {
    const { list } = await opened("ssh")
    await click("button", "Choose a folder")
    await vi.waitFor(async () => {
      await act(settle)
      expect(list).toHaveBeenCalled()
    })
    expect(new Set(list.mock.calls.map(([machineId]) => machineId))).toEqual(
      new Set(["ssh"]),
    )
    expect(document.querySelector("[data-folder-window]")?.textContent).not.toContain(
      "This Mac",
    )
  })

  it("[APPPICK-009|unit|its-computer] asks for no folder on a team server", async () => {
    await opened("ssh", true)
    expect(document.querySelector(".new-project-where")).toBeNull()
  })
})
