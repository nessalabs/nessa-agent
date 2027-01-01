// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import type { EnvironmentList } from "../application/environment-settings"
import type { Removal, Worktree, WorktreeContents } from "../model/worktree-list"
import { EnvironmentTarget } from "./environment-context"
import {
  EnvironmentsProvider,
  type SettingsEnvironments,
  type WorkspaceSettingsGateways,
} from "./environments-provider"
import { WorktreeListRows } from "./worktree-list-rows"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const one = (chat: string, project: string, stands: Worktree["stands"]): Worktree => ({
  sessionId: chat,
  project,
  branch: `nessa/${chat}`,
  folder: `/own/${chat}`,
  stands,
  ...(stands === "removed" ? { removedAtMs: Date.UTC(2026, 11, 30, 12) } : {}),
})
const MB = 1024 ** 2

let host: HTMLDivElement
let root: Root
let kept: Map<string, Worktree[]>
let contents: Record<string, WorktreeContents>
let removal: Removal | "refused"
beforeEach(() => {
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
  removal = "done"
  contents = {
    a: { freesBytes: 300 * MB },
    b: { freesBytes: 40 * MB },
    c: { freesBytes: 7 * MB, heldBy: "other_repository" },
  }
  kept = new Map([
    [
      "local",
      [
        one("a", "/code/web", "used"),
        one("b", "/code/web", "kept"),
        one("c", "/code/api", "kept"),
      ],
    ],
    ["box", []],
  ])
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const stand = (id: string, chat: string, stands: Worktree["stands"]) =>
  kept.set(
    id,
    (kept.get(id) ?? []).map((each) =>
      each.sessionId === chat ? one(chat, each.project, stands) : each,
    ),
  )

const environments: EnvironmentList = {
  list: () => [
    { id: "local", name: "This Mac", online: true },
    { id: "box", name: "Cloud box", online: true },
    { id: "away", name: "Old box", online: false },
    { id: "org:acme", name: "Acme", online: true, isOrganization: true },
  ],
  subscribe: () => () => {},
}

async function draw(target?: string) {
  const gatewaysOf = (id: string) =>
    ({
      worktreeSettings: {
        async worktrees() {
          const all = kept.get(id)
          if (!all) throw new Error("Refused")
          return { all, areMore: false }
        },
        async contents(chat: string) {
          const found = contents[chat]
          if (!found) throw new Error("Refused")
          return found
        },
        async remove(chat: string) {
          if (removal === "refused") throw new Error("Refused")
          if (removal === "done") stand(id, chat, "removed")
          return removal
        },
        async restore(chat: string) {
          stand(id, chat, "kept")
          return "done"
        },
      },
    }) as unknown as WorkspaceSettingsGateways
  const source = { environments, gatewaysOf } as unknown as SettingsEnvironments
  await act(async () =>
    root.render(
      <EnvironmentsProvider
        source={source}
        decisions={undefined}
        host={{ kind: "local", name: "This Mac" }}
        newId={() => "id"}
      >
        <EnvironmentTarget.Provider value={target}>
          <WorktreeListRows />
        </EnvironmentTarget.Provider>
      </EnvironmentsProvider>,
    ),
  )
}

const row = (chat: string) =>
  document.querySelector<HTMLElement>(
    `[data-worktree-kept="${chat}"], [data-worktree-removed="${chat}"]`,
  )
const button = (name: string) =>
  document.querySelector<HTMLButtonElement>(`button[aria-label="${name}"]`)
const press = (name: string) =>
  act(async () => {
    const found = button(name)
    if (!found) throw new Error(`No button ${name}`)
    found.click()
  })

it("[WTLIST-005|test|remove-and-bring-back] removes one that no chat has, and brings it back", async () => {
  await draw("local")
  expect(host.textContent).toContain("In use by chats1 worktree · 300 MB")
  expect(row("b")?.textContent).toContain("webIts chat was deleted · 40 MB")
  await press("Remove web")
  expect(row("b")?.textContent).toContain("Removed ")
  expect(button("Remove web")).toBeNull()
  expect(document.activeElement).toBe(button("Bring back web"))
  await press("Bring back web")
  expect(document.activeElement).toBe(button("Remove web"))
  expect(row("b")?.textContent).toContain("Its chat was deleted · 40 MB")
})

it("[WTLIST-005|test|what-can-not-go] offers no Remove for one that can not be saved, and says when it failed", async () => {
  await draw("local")
  expect(row("c")?.textContent).toContain("Has another repository inside · 7 MB")
  expect(button("Remove api")).toBeNull()
  removal = "not_whole"
  await press("Remove web")
  expect(row("b")?.textContent).toContain("Can’t be saved whole.")
  removal = "refused"
  await press("Remove web")
  expect(row("b")?.textContent).toContain("Couldn’t confirm that. Look again soon.")
  await act(async () => window.dispatchEvent(new Event("focus")))
  expect(row("b")?.textContent).toContain("Its chat was deleted · 40 MB")
  removal = "done"
  await press("Remove web")
  expect(row("b")?.textContent).toContain("Removed ")
})

it("[WTLIST-005|test|sizes-as-they-come] looks again at what holds one when the person comes back", async () => {
  await draw("local")
  contents.c = { freesBytes: 6 * MB }
  await act(async () => window.dispatchEvent(new Event("focus")))
  expect(row("c")?.textContent).toContain("Its chat was deleted · 6 MB")
  expect(button("Remove api")).not.toBeNull()
})

it("[WTLIST-005|test|the-newest-removed] shows the older ones when asked", async () => {
  const gone = Array.from({ length: 12 }, (_, at) =>
    one(`g${at}`, "/code/web", "removed"),
  )
  kept.set("local", gone)
  await draw("local")
  expect(document.querySelectorAll("[data-worktree-removed]")).toHaveLength(10)
  const all = [...document.querySelectorAll("button")].find(
    (each) => each.textContent === "Show all",
  )
  await act(async () => all?.click())
  expect(document.querySelectorAll("[data-worktree-removed]")).toHaveLength(12)
})

it("[WTLIST-005|test|each-environment] names each environment, and says when there are none", async () => {
  kept.set("box", [one("d", "/srv/api", "removed")])
  await draw()
  expect(row("b")?.textContent).toContain("This Mac · Its chat was deleted")
  expect(row("d")?.textContent).toContain("Cloud box · Removed ")
  expect(host.textContent).toContain("Old boxOffline.")
  expect(host.textContent).not.toContain("Acme")
  kept.set("box", [])
  await act(async () => root.unmount())
  root = createRoot(host)
  await draw("box")
  expect(host.textContent).toContain("None yet")
})
