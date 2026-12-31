// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import type { EnvironmentList } from "../application/environment-settings"
import type { RepositorySetup } from "../model/worktree-setups"
import { EnvironmentTarget } from "./environment-context"
import {
  EnvironmentsProvider,
  type SettingsEnvironments,
  type WorkspaceSettingsGateways,
} from "./environments-provider"
import { WorktreeSetupRows } from "./worktree-setup-rows"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const web: RepositorySetup = { folder: "/code/web", commands: ["npm ci"], isOn: true }
const api: RepositorySetup = {
  folder: "/srv/api",
  commands: ["uv sync --frozen"],
  isOn: true,
}

let host: HTMLDivElement
let root: Root
let kept: Map<string, RepositorySetup[]>
let refuses: boolean
beforeEach(() => {
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
  refuses = false
  kept = new Map([
    ["local", [web]],
    ["box", [api]],
  ])
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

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
        async setups() {
          const setups = kept.get(id)
          if (!setups) throw new Error("Refused")
          return { setups, areMore: setups.length > 1 }
        },
        async setSetup(setup: RepositorySetup) {
          if (refuses) throw new Error("Refused")
          const setups = kept.get(id) ?? []
          kept.set(
            id,
            setups.map((each) => (each.folder === setup.folder ? setup : each)),
          )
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
          <WorktreeSetupRows />
        </EnvironmentTarget.Provider>
      </EnvironmentsProvider>,
    ),
  )
}

const row = (folder: string) =>
  document.querySelector<HTMLElement>(`[data-worktree-setup="${folder}"]`)
const press = (element: Element | null | undefined) =>
  act(async () => {
    if (!(element instanceof HTMLElement)) throw new Error("Nothing to press")
    element.click()
  })
const button = (name: string) =>
  [...document.querySelectorAll("button")].find((each) => each.textContent === name)
const write = (text: string) =>
  act(async () => {
    const field = document.querySelector("textarea")
    if (!field) throw new Error("Nothing to write in")
    const set = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")
    set?.set?.call(field, text)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })

it("[WTSETUP-008|test|on-and-off] lists the repositories of each environment and turns one off", async () => {
  await draw()
  expect(row("/code/web")?.textContent).toContain("This Mac · npm ci")
  expect(row("/srv/api")?.textContent).toContain("Cloud box · uv sync --frozen")
  expect(host.textContent).toContain("Old boxOffline.")
  expect(host.textContent).not.toContain("Acme")

  kept.set("local", [{ ...web, commands: ["pnpm install"] }])
  await press(row("/code/web")?.querySelector('[role="switch"]'))
  expect(kept.get("local")).toEqual([{ ...web, commands: ["pnpm install"], isOn: false }])
  expect(row("/code/web")?.textContent).toContain("pnpm install")

  refuses = true
  await press(row("/srv/api")?.querySelector('[role="switch"]'))
  expect(row("/srv/api")?.textContent).toContain("Couldn’t save this change.")
  expect(
    row("/srv/api")?.querySelector('[role="switch"]')?.getAttribute("aria-checked"),
  ).toBe("true")
})

it("[WTSETUP-008|test|own-commands] keeps what the person writes, one command on each line", async () => {
  await draw("box")
  expect(row("/code/web")).toBeNull()
  await press(row("/srv/api")?.querySelector("[data-worktree-setup-edit]"))
  await write(" ")
  expect(button("Save")?.disabled).toBe(true)
  await write("uv sync --frozen\nmake database\n")
  refuses = true
  await press(button("Save"))
  expect(document.querySelector('[role="alert"]')?.textContent).toContain("Couldn’t save")
  refuses = false
  await press(button("Save"))
  expect(document.querySelector("textarea")).toBeNull()
  expect(kept.get("box")).toEqual([
    { ...api, commands: ["uv sync --frozen", "make database"] },
  ])
})

it("[WTSETUP-008|test|on-and-off] says when there is nothing, and when a list can't be read", async () => {
  kept.set("box", [])
  await draw("box")
  expect(host.textContent).toContain("None yet")
  expect(host.textContent).not.toContain("There are more")
  kept.set("box", [api, { ...api, folder: "/srv/web" }])
  await draw("local")
  await draw("box")
  expect(host.textContent).toContain("There are more than fit here")
  kept.delete("local")
  await draw("local")
  expect(host.textContent).toContain("Couldn’t read this.")
  kept.set("local", [web])
  await press(button("Reload"))
  expect(row("/code/web")).not.toBeNull()
})
