// @vitest-environment jsdom
import * as React from "react"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type {
  DecisionSettingsGateway,
  EasyChoiceSettings,
} from "../adapters/decision-settings-gateway"
import { DecisionSettingsRows } from "./decision-settings-rows"
import { environmentChatSettings } from "../adapters/environment-settings-gateway"
import type { EnvironmentList } from "../application/environment-settings"
import {
  EnvironmentsProvider,
  type WorkspaceSettingsGateways,
} from "./environments-provider"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let container: HTMLDivElement
let root: Root

beforeEach(() => {
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})

afterEach(() => {
  act(() => root.unmount())
  container.remove()
})

/** A gateway that keeps what it is given, as the real one does. */
function keeping(
  start: EasyChoiceSettings = {
    easyChoices: "wait",
    easyAfterSeconds: 300,
    screen: true,
    rev: 1,
  },
) {
  let kept = start
  const gateway = {
    read: vi.fn(async () => kept),
    set: vi.fn(async (next: EasyChoiceSettings) => {
      kept = { ...next, rev: next.rev + 1 }
      return kept
    }),
  } satisfies DecisionSettingsGateway
  return gateway
}

const settle = () => act(async () => {})

const environments: EnvironmentList = {
  list: () => [{ id: "local", name: "This Mac", online: true, keepsPeople: true }],
  subscribe: () => () => {},
}

function settingsOver(decisionSettings: DecisionSettingsGateway) {
  const gatewaysOf = () => ({ decisionSettings }) as unknown as WorkspaceSettingsGateways
  return {
    environments,
    descriptionsOf: undefined,
    gatewaysOf,
    chat: environmentChatSettings(environments, gatewaysOf),
  }
}

async function draw(gateway: DecisionSettingsGateway | undefined) {
  const source = gateway && settingsOver(gateway)
  act(() =>
    root.render(
      <EnvironmentsProvider
        source={source}
        decisions={gateway}
        host={{ kind: "local", name: "This Mac" }}
        newId={() => "id"}
      >
        <DecisionSettingsRows />
      </EnvironmentsProvider>,
    ),
  )
  await settle()
}

const level = () => container.querySelector<HTMLElement>("[data-auto-pick]")
const levelButton = () =>
  container.querySelector<HTMLButtonElement>("[data-auto-pick-choice]")
const choose = async (id: string) => {
  await act(async () => {
    levelButton()?.focus()
    levelButton()?.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
    )
  })
  act(() => document.querySelector<HTMLElement>(`[data-value="${id}"]`)?.click())
  await settle()
}
const amount = () =>
  container.querySelector<HTMLInputElement>("[data-auto-pick-amount]") as HTMLInputElement
const typeAndEnter = async (text: string) => {
  const input = amount()
  act(() => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(input, text)
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
  act(() => {
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
  })
  await settle()
}

it("shows the kept wait in its largest whole unit", async () => {
  await draw(
    keeping({ easyChoices: "wait", easyAfterSeconds: 7200, screen: true, rev: 1 }),
  )
  expect(amount().value).toBe("2")
  expect(container.textContent).toContain("hours")
  expect(level()?.dataset.autoPick).toBe("wait")
})

it("[DHLP-013|test|one-easy-choice-setting] saves who settles easy choices, on the revision it read, and rests the wait when it is you", async () => {
  const gateway = keeping()
  await draw(gateway)
  await choose("helper")
  expect(gateway.set).toHaveBeenLastCalledWith({
    easyChoices: "helper",
    easyAfterSeconds: 300,
    screen: true,
    rev: 1,
  })
  expect(amount().disabled).toBe(false)
  await choose("you")
  expect(gateway.set).toHaveBeenLastCalledWith({
    easyChoices: "you",
    easyAfterSeconds: 300,
    screen: true,
    rev: 2,
  })
  expect(level()?.dataset.autoPick).toBe("you")
  expect(amount().disabled).toBe(true)
})

it("saves a typed wait, and says what it takes when it is out of range", async () => {
  const gateway = keeping()
  await draw(gateway)
  await typeAndEnter("12")
  expect(gateway.set).toHaveBeenLastCalledWith({
    easyChoices: "wait",
    easyAfterSeconds: 720,
    screen: true,
    rev: 1,
  })
  await typeAndEnter("0")
  expect(container.querySelector('[role="alert"]')?.textContent).toBe(
    "1 to 1,440 minutes.",
  )
  await typeAndEnter("1441")
  expect(gateway.set).toHaveBeenCalledTimes(1)
})

it("says it could not read, and reads again on Reload", async () => {
  const gateway = keeping()
  gateway.read.mockRejectedValueOnce(new Error("offline"))
  await draw(gateway)
  expect(container.textContent).toContain("Couldn’t read this.")
  const reload = [...container.querySelectorAll("button")].find(
    (button) => button.textContent === "Reload",
  )
  act(() => reload?.click())
  await settle()
  expect(container.textContent).not.toContain("Couldn’t read this.")
  expect(amount().value).toBe("5")
})

it("rests with no gateway", async () => {
  await draw(undefined)
  expect(container.textContent).toContain("Connect a gateway")
  expect(levelButton()?.disabled).toBe(true)
})

it("keeps a choice made while another is being saved, and sends it on the revision that saved", async () => {
  const gateway = keeping()
  const save = gateway.set.getMockImplementation()
  let finish = () => {}
  gateway.set.mockImplementationOnce(async (next) => {
    await new Promise<void>((resolve) => (finish = resolve))
    return save?.(next) ?? next
  })
  await draw(gateway)
  await choose("helper")
  await choose("you")
  expect(gateway.set).toHaveBeenCalledTimes(1)
  finish()
  await settle()
  await settle()
  expect(gateway.set).toHaveBeenCalledTimes(2)
  expect(gateway.set).toHaveBeenLastCalledWith({
    easyChoices: "you",
    easyAfterSeconds: 300,
    screen: true,
    rev: 2,
  })
  expect(level()?.dataset.autoPick).toBe("you")
})
