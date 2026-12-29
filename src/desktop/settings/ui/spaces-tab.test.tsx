// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { AwsSetupView } from "@nessa/client/internal"
import { ClockProvider } from "../../../clock"
import { desktopEventBus } from "../../adapters/desktop-event-bus"
import { DevicesProvider } from "../../devices"
import type { AwsSetupGateway } from "../../devices/adapters/aws-setup-gateway"
import type { DevicesGateway } from "../../devices/adapters/devices-gateway"
import { SettingsPageChosen } from "./settings-controls"
import { SpacesTab } from "./spaces-tab"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let root: Root
let host: HTMLElement
beforeEach(() => {
  vi.useFakeTimers()
  host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  vi.useRealTimers()
  document.body.replaceChildren()
})

function awsAt(step?: AwsSetupView["step"]) {
  const state = { reads: 0, step, answers: true }
  const never = () => new Promise<never>(() => {})
  const aws: AwsSetupGateway = {
    pollMs: 5_000,
    signIn: {
      timeZone: "America/Vancouver",
      pollMs: 5,
      openingPollMs: 5,
      read: async () => ({ ok: true, value: undefined }),
      begin: never,
      renew: never,
      choose: never,
      cancel: never,
      open: () => {},
    },
    profiles: never,
    read: async () => {
      state.reads += 1
      if (!state.answers) return { ok: false }
      return {
        ok: true,
        value: state.step && {
          setup: 1,
          run: 1,
          profile: "team-admin",
          region: "us-west-2",
          release: "1.2.0",
          step: state.step,
          changes: [],
          made: [],
          undoing: false,
          truncated: false,
        },
      }
    },
    begin: never,
    template: never,
    plan: never,
    back: never,
    approve: never,
    remove: never,
    again: never,
    served: never,
    close: never,
  }
  return { aws, state }
}

async function mount(awsSetup: AwsSetupGateway | undefined, chosen = 0) {
  const unanswered = async () => ({
    ok: false as const,
    failure: { kind: "unanswered" as const },
  })
  const gateway: DevicesGateway = {
    pollMs: 5_000,
    ...(awsSetup ? { awsSetup } : {}),
    list: async () => ({ ok: true, value: {} }),
    load: async () => ({ ok: true, value: undefined }),
    linked: async () => ({ ok: true, value: [] }),
    allow: unanswered,
    decline: unanswered,
    alwaysAllow: unanswered,
    onWaiting: () => () => {},
  }
  await act(async () =>
    root.render(
      <ClockProvider now={() => 1_000_000} elapsed={() => 1_000_000}>
        <DevicesProvider gateway={gateway}>
          <SettingsPageChosen.Provider value={chosen}>
            <SpacesTab />
          </SettingsPageChosen.Provider>
        </DevicesProvider>
      </ClockProvider>,
    ),
  )
}
const server = () => host.querySelector<HTMLElement>("[data-team-server]")
const openServer = async () => {
  await act(async () =>
    host.querySelector<HTMLButtonElement>("[data-team-server-open]")?.click(),
  )
  await act(async () => vi.dynamicImportSettled())
}

it("[AWSDEP-016|test|teams-page-lists-the-aws-setup] shows the setup the gateway has open on AWS, and opens it", async () => {
  await mount(awsAt("following").aws)
  expect(server()?.dataset.teamServer).toBe("following")
  expect(server()?.textContent).toContain("Setting up · team-admin · us-west-2")
  expect(server()?.textContent).toContain("Open…")
  await openServer()
  expect(
    host.querySelector('[data-devices-page="add-aws"][data-aws-page="working"]'),
  ).not.toBeNull()
  await act(async () =>
    host.querySelector<HTMLButtonElement>('[data-devices-action="back"]')?.click(),
  )
  expect(server()).not.toBeNull()
})

it("keeps what the last read said while the gateway does not answer", async () => {
  const { aws, state } = awsAt("following")
  await mount(aws)
  expect(state.reads).toBe(1)
  state.answers = false
  await act(async () => vi.advanceTimersByTime(5_000))
  expect(state.reads).toBe(2)
  expect(server()?.dataset.teamServer).toBe("following")
  state.answers = true
  state.step = undefined
  await act(async () => vi.advanceTimersByTime(5_000))
  expect(server()?.dataset.teamServer).toBe("none")
  expect(server()?.textContent).toContain("Set up…")
})

it("leaves the setup when Teams is chosen again, and gives the keyboard back to what opened it", async () => {
  const { aws } = awsAt("following")
  await mount(aws)
  await openServer()
  expect(server()).toBeNull()
  await mount(aws, 1)
  expect(server()).not.toBeNull()
  expect(document.activeElement?.hasAttribute("data-team-server-open")).toBe(true)
})

it("drops a read that a later one overtook", async () => {
  const answers: ((step: AwsSetupView["step"] | undefined) => void)[] = []
  const shown = await awsAt("following").aws.read()
  await mount({
    ...awsAt().aws,
    read: () =>
      new Promise((resolve) =>
        answers.push((step) =>
          resolve({
            ok: true,
            value: step && shown.ok && shown.value ? { ...shown.value, step } : undefined,
          }),
        ),
      ),
  })
  await act(async () => vi.advanceTimersByTime(5_000))
  expect(answers).toHaveLength(2)
  await act(async () => answers[1]?.(undefined))
  await act(async () => answers[0]?.("following"))
  expect(server()?.dataset.teamServer).toBe("none")
})

it("offers no server where the gateway sets none up", async () => {
  await mount(undefined)
  expect(server()).toBeNull()
})

it("hands the finished server's address to Join a team", async () => {
  const { aws } = awsAt("ready")
  const asked: (string | undefined)[] = []
  const stop = desktopEventBus.on("join-organization", ({ address }) =>
    asked.push(address),
  )
  await mount({
    ...aws,
    served: async () => ({
      ok: true,
      value: { origin: "https://team.example.com", recorded: true },
    }),
  })
  await openServer()
  await act(async () => vi.advanceTimersByTime(0))
  await act(async () =>
    host.querySelector<HTMLButtonElement>('[data-aws-action="connect"]')?.click(),
  )
  stop()
  expect(asked).toEqual(["team.example.com"])
  expect(server()).not.toBeNull()
})
