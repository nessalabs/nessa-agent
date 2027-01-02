// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { Refusal } from "@nessa/client/internal"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../../clock"
import { sampleMachineFolders } from "../../../folder-picker/testing"
import { MachineFoldersContext } from "../../../folder-picker/ui/machine-folders-context"
import { makeDesktopStore } from "../../../store"
import type { ChannelSource } from "../../application/ports"
import { createQuestionFlights } from "../../application/question-flights"
import { draftChannel } from "../../adapters/store/commands"
import { workspaceActions } from "../../adapters/store/slice"
import { fakeSource, keptFilter, roomyGrid, settle, silentChatActs } from "../../testing"
import { inMemoryIssues } from "../../../issues/adapters/in-memory/in-memory-issues"
import type { IssuesGateway } from "../../../issues/application/ports"
import { IssuesProvider } from "../../../issues/ui/issues-context"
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
const where = () => document.querySelector<HTMLElement>(".new-project-where")
const works = () => where()?.textContent
const pickWhere = async (text: string) => {
  await vi.waitFor(async () => {
    await act(async () => new Promise((done) => setTimeout(done, 0)))
    if (where()?.getAttribute("aria-expanded") === "false")
      await act(async () =>
        where()?.dispatchEvent(
          new MouseEvent("pointerdown", { bubbles: true, cancelable: true, button: 0 }),
        ),
      )
    expect(find('[role="menuitemradio"]', text)).toBeDefined()
  })
  await click('[role="menuitemradio"]', text)
}

const timers = { after: () => () => undefined, now: () => 1_000 }

async function opened(
  gatewayId?: string,
  isOrganization = false,
  repositories?: IssuesGateway["repositories"],
) {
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
    chatActs: silentChatActs,
    channels: { issueSources: repositories !== undefined } as ChannelSource,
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
  const board = inMemoryIssues()
  const issues = repositories && {
    gateway: () => ({ ...board, repositories }) as IssuesGateway,
  }
  root = createRoot(document.body.appendChild(document.createElement("div")))
  await act(async () =>
    root.render(
      <Provider store={store}>
        <MachineFoldersContext.Provider value={source}>
          <ClockProvider now={() => 1_000} elapsed={() => 1_000}>
            <IssuesProvider
              source={issues}
              timers={timers}
              newId={() => `issue-${++next}`}
            >
              <NewChannelHost />
            </IssuesProvider>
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
    expect(works()).toBe("Works in a new folder")
    await pickWhere("Choose a folder…")
    await press("Desktop")
    await click("button", "Choose")
    expect(works()).toBe("Works in Desktop")
    expect(store.getState().workspace.channelCreation?.draft.folder).toBe(
      "/Users/saurav/Desktop",
    )
    await pickWhere("Choose a folder…")
    await click("[data-folder-window] button", "Cancel")
    expect(works()).toBe("Works in Desktop")
    expect(document.querySelector(".new-project")).not.toBeNull()
    await pickWhere("Works in a new folder")
    expect(works()).toBe("Works in a new folder")
    expect(store.getState().workspace.channelCreation?.draft.folder).toBeNull()
  })

  it("[APPPICK-009|unit|its-computer] shows the folders of the computer the project is on, and no other", async () => {
    const { list } = await opened("ssh")
    await pickWhere("Choose a folder…")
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
    expect(where()).toBeNull()
  })
})

describe("where a new project's tasks are kept", () => {
  const tasks = () => document.querySelector<HTMLElement>('[aria-label^="Tasks from"]')

  it("[NEWPROJ-001|unit|tasks-with-repositories] offers the repositories GitHub lists, and keeps the one picked", async () => {
    const { store } = await opened(undefined, false, inMemoryIssues().repositories)
    await vi.waitFor(async () => {
      await act(settle)
      expect(tasks()?.textContent).toBe("Tasks in Nessa")
    })
    await act(async () =>
      tasks()?.dispatchEvent(
        new MouseEvent("pointerdown", { bubbles: true, cancelable: true, button: 0 }),
      ),
    )
    await click('[role="menuitemradio"]', "nessalabs/gateway")
    expect(tasks()?.textContent).toBe("nessalabs/gateway")
    expect(store.getState().workspace.channelCreation?.draft.issues).toEqual({
      kind: "github",
      repository: "nessalabs/gateway",
    })
  })

  it("[NEWPROJ-001|unit|tasks-without-github] shows no tasks menu while GitHub is not connected, unless a repository is chosen", async () => {
    const repositories = vi.fn(async () => {
      throw new Refusal("github.listRepositories", "github_not_connected", "no", {
        message: "not connected",
        listed: true,
      })
    })
    const { store } = await opened(undefined, false, repositories)
    await vi.waitFor(() => expect(repositories).toHaveBeenCalled())
    await act(settle)
    expect(tasks()).toBeNull()
    await act(async () => {
      store.dispatch(
        draftChannel({
          change: { issues: { kind: "github", repository: "nessalabs/gateway" } },
        }),
      )
    })
    expect(tasks()?.textContent).toBe("nessalabs/gateway")
  })

  it("[NEWPROJ-001|unit|tasks-unread] says in the menu that the repositories could not be read", async () => {
    await opened(undefined, false, async () => {
      throw new Error("lost")
    })
    await vi.waitFor(async () => {
      await act(settle)
      expect(tasks()?.textContent).toBe("Tasks in Nessa")
    })
    await act(async () =>
      tasks()?.dispatchEvent(
        new MouseEvent("pointerdown", { bubbles: true, cancelable: true, button: 0 }),
      ),
    )
    const said = await seen('[role="menuitemradio"]', "Couldn’t read GitHub repositories")
    expect(said.getAttribute("aria-disabled")).toBe("true")
  })
})
