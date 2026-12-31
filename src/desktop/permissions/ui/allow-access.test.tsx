// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import type { GrantStatus, GuideView } from "../../../host"
import { AllowAccess } from "./allow-access"
import { PermissionGrantsProvider } from "./permission-grants-context"

let root: Root

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  root = createRoot(document.createElement("div"))
})

afterEach(() => act(() => root.unmount()))

const guide = (permission = "messages", attempt = 1): GuideView => ({
  attempt,
  permission,
  stage: "waiting",
  target: "hidden",
  card: null,
  targetArea: null,
})

async function asking(
  first: GrantStatus,
  {
    mayAsk = true,
    shown = guide(),
    waits,
  }: { mayAsk?: boolean; shown?: GuideView | null; waits?: Promise<void> } = {},
) {
  const mac = { status: first, opened: 0, closed: [] as (number | null)[], heard: 0 }
  let hear: (view: GuideView | null) => void = () => {}
  const told: (boolean | undefined)[] = []
  const grants = {
    status: async () => mac.status,
    open: async () => {
      mac.opened += 1
      await waits
      return { status: mac.status, attempt: 1 }
    },
    close: async (attempt: number | null) => void mac.closed.push(attempt),
    onView: async (handler: typeof hear) => {
      mac.heard += 1
      hear = handler
      handler(shown)
      return () => void (mac.heard -= 1)
    },
  }
  await act(async () =>
    root.render(
      <PermissionGrantsProvider value={{ offered: [], grants }}>
        <AllowAccess
          permission="messages"
          mayAsk={async () => mayAsk}
          onDone={(allowed) => told.push(allowed)}
        />
      </PermissionGrantsProvider>,
    ),
  )
  return { mac, told, shows: (view: GuideView | null) => act(async () => hear(view)) }
}

it("[APPPICK-010|test|allowed-already] answers at once what macOS allows already", async () => {
  const { mac, told } = await asking("granted")
  expect(told).toEqual([true])
  expect(mac.heard).toBe(0)
})

it("[APPPICK-010|test|told-when-allowed] waits for the guide, then says what macOS says", async () => {
  const { mac, told, shows } = await asking("not-granted")
  expect(told).toEqual([])
  mac.status = "granted"
  await shows(null)
  expect(told).toEqual([true])
  expect(mac).toMatchObject({ opened: 1, closed: [], heard: 0 })
})

it("[APPPICK-010|test|closed-is-null] says no when the guide is closed or gives way to another", async () => {
  for (const next of [null, guide("accessibility", 2), guide("messages", 2)]) {
    const { told, shows } = await asking("not-granted")
    await shows(next)
    expect(told).toEqual([false])
    act(() => root.render(null))
  }
})

it("[APPPICK-010|test|closed-is-null] says no when another guide was asked for before this one opened", async () => {
  for (const shown of [null, guide("accessibility", 2), guide("messages", 2)]) {
    expect((await asking("not-granted", { shown })).told).toEqual([false])
    act(() => root.render(null))
  }
})

it("[APPPICK-003|test|page-left] closes its guide with the page, and nobody else's", async () => {
  const { mac, told } = await asking("not-granted")
  act(() => root.render(null))
  expect(mac).toMatchObject({ closed: [1], heard: 0 })
  expect(told).toEqual([])
  const done = await asking("not-granted", { shown: guide("messages", 2) })
  act(() => root.render(null))
  expect(done.mac.closed).toEqual([])
})

it("[APPPICK-003|test|page-left] names its own guide when the page goes before the guide opened", async () => {
  let release = () => {}
  const waits = new Promise<void>((resolve) => (release = resolve))
  const { mac } = await asking("not-granted", { shown: guide("messages", 2), waits })
  act(() => root.render(null))
  expect(mac.closed).toEqual([])
  await act(async () => release())
  expect(mac).toMatchObject({ closed: [1], heard: 0 })
})

it("[APPPICK-010|test|cannot-ask] says when this Mac has nothing to let in, or it may not be asked", async () => {
  expect((await asking("not-applicable")).told).toEqual([undefined])
  act(() => root.render(null))
  const refused = await asking("not-granted", { mayAsk: false })
  expect(refused.told).toEqual([undefined])
  expect(refused.mac.opened).toBe(0)
})
