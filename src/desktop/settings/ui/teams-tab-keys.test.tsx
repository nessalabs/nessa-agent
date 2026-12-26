// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { configureStore } from "@reduxjs/toolkit"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { NessaRpcError } from "@nessa/client/internal"
import { ClockProvider } from "../../../clock"
import { changeFeatures } from "../../app-mode"
import type { KeyChange, ModelKeys } from "../../teams"
import type { TeamsGateway } from "../adapters/teams-gateway"
import { TeamsProvider } from "./teams-context"
import { TeamsTab } from "./teams-tab"

let root: Root
let host: HTMLDivElement
beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  localStorage.removeItem("nessa.desktop.app-mode")
  changeFeatures({ kind: "mode", mode: "advanced" })
  changeFeatures({ kind: "feature", id: "teams", on: true })
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  document.body.innerHTML = ""
  localStorage.removeItem("nessa.desktop.app-mode")
})

const store = configureStore({
  reducer: () => ({ workspace: { channels: [], sessions: {}, catalogs: {} } }),
})

function teamsWith(
  modelKeys: TeamsGateway["modelKeys"],
  changeKey: TeamsGateway["changeKey"] = async (revision) => revision + 1,
) {
  return {
    list: async () => ({
      revision: 1,
      teams: [
        { groupId: "org", parentId: null, name: "Nessa Labs", memberCount: 2 },
        { groupId: "design", parentId: "org", name: "Design", memberCount: 1 },
      ],
    }),
    people: async () => [],
    membership: async () => "gateway" as const,
    profiles: async () => ({ revision: 1, profiles: [], models: [] }),
    modelKeys,
    changeKey,
  } as unknown as TeamsGateway
}

const settle = async () => {
  for (let i = 0; i < 10; i++) await act(async () => Promise.resolve())
}

async function openDesign(gateway: TeamsGateway) {
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 0} elapsed={() => 0}>
          <TeamsProvider gateway={gateway}>
            <TeamsTab />
          </TeamsProvider>
        </ClockProvider>
      </Provider>,
    ),
  )
  await settle()
  const design = [...host.querySelectorAll<HTMLElement>(".teams-row-main")].find((each) =>
    each.textContent?.includes("Design"),
  )
  await act(async () => design?.click())
  await settle()
}

const press = async (label: string) => {
  const button = [...document.querySelectorAll("button")].find(
    (each) => each.getAttribute("aria-label") === label || each.textContent === label,
  )
  if (!button) throw new Error(`no ${label} button`)
  await act(async () => button.click())
  await settle()
}

const typeKey = async (value: string) => {
  const field = document.querySelector<HTMLInputElement>('input[type="password"]')
  if (!field) throw new Error("no key field")
  await act(async () => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(field, value)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

it("[MACC-006|test|no-key-says-where-to-add-one] a member the gateway refuses is told only an admin manages teams", async () => {
  const forbidden = async (): Promise<never> => {
    throw new NessaRpcError("not_allowed", "admins only")
  }
  const member = { ...teamsWith(forbidden), list: forbidden } as unknown as TeamsGateway
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 0} elapsed={() => 0}>
          <TeamsProvider gateway={member}>
            <TeamsTab />
          </TeamsProvider>
        </ClockProvider>
      </Provider>,
    ),
  )
  await settle()
  expect(host.textContent).toContain("Only an admin of this organization manages teams.")
  expect(host.querySelector("[data-model-keys]")).toBeNull()
})

it("[MACC-006|test|no-key-says-where-to-add-one] keys that cannot be read again after a change are not shown as they were", async () => {
  let reads = 0
  await openDesign(
    teamsWith(async () => {
      reads += 1
      if (reads > 1) throw new Error("store unavailable")
      return { revision: 1, keys: [], fallsBackToOrganization: false }
    }),
  )
  await press("Add the OpenAI key")
  await typeKey("sk-one")
  await press("Save")
  const section = host.querySelector("[data-model-keys]")
  expect(section?.querySelector("[data-model-key]")).toBeNull()
  expect(section?.textContent).toContain("Model keys couldn’t be read again.")
})

it("[MACC-006|test|no-key-says-where-to-add-one] a team's page says the organization's key pays, and each change is sent at the latest revision and read again", async () => {
  let revision = 4
  let keys: ModelKeys["keys"] = []
  const read = vi.fn(async (): Promise<ModelKeys> => ({
    revision,
    keys,
    fallsBackToOrganization: !keys.includes("anthropic"),
  }))
  const sent: [number, KeyChange][] = []
  const changeKey = vi.fn(async (at: number, _team: string, change: KeyChange) => {
    sent.push([at, change])
    revision = at + 1
    keys = change.kind === "set" ? [change.provider] : []
    return revision
  })
  let held: (() => void) | undefined
  const slowRead = vi.fn(() =>
    read.mock.calls.length === 0
      ? read()
      : new Promise<ModelKeys>((resolve) => {
          held = () => void read().then(resolve)
        }),
  )
  await openDesign(teamsWith(slowRead, changeKey))
  const holds = (provider: string) =>
    host.querySelector(`[data-model-key="${provider}"]`)?.hasAttribute("data-key-held")
  expect(host.querySelector("[data-model-keys-fallback]")).not.toBeNull()
  expect(holds("anthropic")).toBe(false)
  expect(holds("openai")).toBe(false)
  await press("Add the OpenAI key")
  await typeKey("sk-one")
  await press("Save")
  expect(sent).toEqual([[4, { kind: "set", provider: "openai", key: "sk-one" }]])
  expect(slowRead.mock.calls.length).toBe(2)
  await press("Add the Anthropic key")
  await typeKey("sk-two")
  await press("Save")
  expect(sent[1]).toEqual([5, { kind: "set", provider: "anthropic", key: "sk-two" }])
  await act(async () => held?.())
  await settle()
  expect(holds("anthropic")).toBe(true)
  expect(host.querySelector("[data-model-keys-fallback]")).toBeNull()
})
