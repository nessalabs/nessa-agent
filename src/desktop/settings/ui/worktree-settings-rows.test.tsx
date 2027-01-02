// @vitest-environment jsdom
import type { WorktreeSettings } from "@nessa/client/internal"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import { changeFeatures } from "../../app-mode"
import {
  followStartsInOwnWorktree,
  usualPlacePreference,
} from "../../workspace/adapters/storage/usual-place-preference"
import { environmentChatSettings } from "../adapters/environment-settings-gateway"
import {
  inMemoryEnvironmentSettings,
  type InMemoryEnvironmentSettings,
} from "../adapters/in-memory-environment-settings"
import type { EnvironmentList } from "../application/environment-settings"
import { EnvironmentTarget } from "./environment-context"
import {
  EnvironmentsProvider,
  type WorkspaceSettingsGateways,
} from "./environments-provider"
import { WorktreeSettingsRows } from "./worktree-settings-rows"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let container: HTMLDivElement
let root: Root
let kept: InMemoryEnvironmentSettings<WorktreeSettings>

beforeEach(() => {
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
  kept = inMemoryEnvironmentSettings<WorktreeSettings>({
    local: { shareDiskSpace: true, clearOldWorktrees: true },
    box: { shareDiskSpace: true, clearOldWorktrees: true },
  })
})

afterEach(() => {
  act(() => root.unmount())
  usualPlacePreference.choose("folder")
  changeFeatures({ kind: "mode", mode: "simple" })
  container.remove()
})

const environments: EnvironmentList = {
  list: () => [
    { id: "local", name: "This Mac", online: true },
    { id: "box", name: "Cloud box", online: true },
    { id: "org:acme", name: "Acme", online: true, isOrganization: true },
  ],
  subscribe: () => () => {},
}

const settle = () => act(async () => {})

async function draw() {
  const gatewaysOf = (id: string) =>
    ({
      worktreeSettings: {
        read: () => kept.read(id),
        set: (change: Partial<WorktreeSettings>) => kept.change(id, change),
      },
    }) as unknown as WorkspaceSettingsGateways
  const chat = environmentChatSettings(environments, gatewaysOf)
  const source = { environments, descriptionsOf: undefined, gatewaysOf, chat }
  const on = async (target: string | undefined) => {
    act(() =>
      root.render(
        <EnvironmentsProvider
          source={source}
          decisions={undefined}
          host={{ kind: "local", name: "This Mac" }}
          newId={() => "id"}
        >
          <EnvironmentTarget.Provider value={target}>
            <WorktreeSettingsRows />
          </EnvironmentTarget.Provider>
        </EnvironmentsProvider>,
      ),
    )
    await settle()
  }
  await on(undefined)
  return on
}

const control = (id = "share-disk-space") =>
  container.querySelector<HTMLElement>(`[data-setting="${id}"] [role="switch"]`)
const press = async (id?: string) => {
  act(() => control(id)?.click())
  await settle()
}
const both = () => [kept.kept("local"), kept.kept("box")].map((of) => of?.shareDiskSpace)

it("[SHAREDISK-006|unit|the-switch] turns sharing on and off for all environments or one", async () => {
  const on = await draw()
  expect(control()?.getAttribute("aria-checked")).toBe("true")
  const described = control()?.getAttribute("aria-describedby") ?? ""
  expect(document.getElementById(described)?.textContent).toContain("New worktrees")
  await press()
  expect(both()).toEqual([false, false])
  expect(control()?.getAttribute("aria-checked")).toBe("false")

  await on("box")
  await press()
  expect(both()).toEqual([false, true])
  await on(undefined)
  expect(container.textContent).toContain("Different on Cloud box.")
})

it("[SHAREDISK-006|unit|the-switch] is not shown for an organization, which makes no worktrees", async () => {
  const on = await draw()
  expect(container.textContent).not.toContain("Acme")
  await on("org:acme")
  expect(container.textContent).toBe("")
})

it("[SHAREDISK-006|unit|the-switch] says when the choice can't be read or saved", async () => {
  kept.fault("local", "refused")
  kept.fault("box", "refused")
  await draw()
  expect(container.textContent).toContain("Couldn’t read this on This Mac, Cloud box.")
  expect(control()).toBeNull()
  kept.fault("local", undefined)
  await act(async () => {
    const again = [...container.querySelectorAll("button")]
    again.find((each) => each.textContent === "Reload")?.click()
  })
  kept.fault("local", "refused")
  await press()
  expect(container.textContent).toContain("missed this change.")
  expect(kept.kept("local")).toEqual({ shareDiskSpace: true, clearOldWorktrees: true })
})

it("[WTCLEAR-005|unit|the-switch] turns clearing up on and off and leaves sharing as it is", async () => {
  const on = await draw()
  expect(control("clear-old-worktrees")?.getAttribute("aria-checked")).toBe("true")
  await press("clear-old-worktrees")
  const off = { shareDiskSpace: true, clearOldWorktrees: false }
  expect([kept.kept("local"), kept.kept("box")]).toEqual([off, off])
  await on("box")
  await press("clear-old-worktrees")
  expect(kept.kept("local")).toEqual(off)
  expect(kept.kept("box")).toEqual({ shareDiskSpace: true, clearOldWorktrees: true })
})

it("[BASECHOICE-007|unit|the-setting] starts as the project's folder and keeps what the person picks", async () => {
  await draw()
  const trigger = () =>
    container.querySelector<HTMLElement>(
      '[data-setting="new-chats-work-in"] [data-choice-trigger]',
    )
  expect(trigger()?.dataset.choice).toBe("folder")
  await act(async () =>
    trigger()?.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
    ),
  )
  await act(async () =>
    document
      .querySelector<HTMLElement>('[role="menuitemradio"][data-value="own"]')
      ?.click(),
  )
  expect(trigger()?.dataset.choice).toBe("own")
  expect(usualPlacePreference.current()).toBe("own")
  usualPlacePreference.choose("else" as never)
  expect(usualPlacePreference.current()).toBe("folder")
})

it("[BASECHOICE-007|unit|only-with-worktrees-on] holds only in Advanced mode with Worktrees on", () => {
  const told: boolean[] = []
  const stop = followStartsInOwnWorktree((own) => told.push(own))
  const last = () => told.at(-1)
  usualPlacePreference.choose("own")
  expect(last()).toBe(false)
  changeFeatures({ kind: "mode", mode: "advanced" })
  expect(last()).toBe(true)
  changeFeatures({ kind: "feature", id: "own-worktree", on: false })
  expect(last()).toBe(false)
  changeFeatures({ kind: "feature", id: "own-worktree", on: true })
  usualPlacePreference.choose("folder")
  expect(last()).toBe(false)
  stop()
})
