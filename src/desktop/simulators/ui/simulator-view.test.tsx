// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import type { PictureReader, SimulatorsSource } from "../application/ports"
import type { PhoneInput } from "../model/phone-inputs"
import type { PhonesListed } from "../model/phones"
import { sampleSimulators } from "../testing"
import { SimulatorView } from "./simulator-view"

let root: Root
let host: HTMLDivElement
let now = 0

beforeEach(() => {
  vi.useFakeTimers()
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  now = 0
  host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  vi.unstubAllGlobals()
  vi.useRealTimers()
})

const still = { kind: "still", bytes: Uint8Array.of(1) } as const

function phones(mac: Partial<PhonesListed> = {}) {
  const readers: { phoneId: string; reader: PictureReader; closed: boolean }[] = []
  const inputs: PhoneInput[] = []
  const asked: string[] = []
  const sample = sampleSimulators({
    after: (ms, run) => setTimeout(run, ms),
    mac,
    startMs: 500,
  })
  const source: SimulatorsSource = {
    ...sample,
    start: (phoneId) => {
      asked.push(`start ${phoneId}`)
      return sample.start(phoneId)
    },
    install: (part) => {
      asked.push(`install ${part}`)
      return sample.install(part)
    },
    input: async (_, input) => {
      inputs.push(input)
      return { ok: true, value: undefined }
    },
    watch: (phoneId, reader) => {
      const open = { phoneId, reader, closed: false }
      readers.push(open)
      return { close: () => void (open.closed = true) }
    },
  }
  return { source, readers, inputs, asked }
}

async function show(source: SimulatorsSource, beside?: string) {
  const onBeside = vi.fn()
  const onTurnedOff = vi.fn()
  const draw = (at: string | undefined) =>
    act(async () =>
      root.render(
        <ClockProvider now={() => now} elapsed={() => now}>
          <SimulatorView
            here={{ source, draw: () => ({ draw: async () => {}, close: () => {} }) }}
            beside={at}
            onBeside={onBeside}
            onTurnedOff={onTurnedOff}
          >
            {({ toolbar, page }) => (
              <>
                {toolbar}
                {page}
              </>
            )}
          </SimulatorView>
        </ClockProvider>,
      ),
    )
  await draw(beside)
  return { onBeside, onTurnedOff, draw }
}

const pass = (ms: number) => act(async () => void (await vi.advanceTimersByTimeAsync(ms)))
const the = (name: string) =>
  [...document.querySelectorAll<HTMLElement>("button, a, [role=menuitem]")].find(
    (each) => (each.getAttribute("aria-label") ?? each.textContent)?.trim() === name,
  )
const press = async (name: string) => {
  const found = the(name)
  if (!found) throw new Error(`no ${name} in: ${document.body.textContent}`)
  await act(async () => found.click())
}
const on = (phoneId: string) => ({
  phones: [{ phoneId, name: "iPhone 17", system: "iOS 27.0", power: "on" as const }],
})
const screen = () => {
  const found = host.querySelector<HTMLElement>("[role=application]")
  if (!found) throw new Error("no picture")
  return found
}

it("[SIMVIEW-004|test|installs-first,beside-the-chat] installs the phone and helper, starts, and puts the phone beside the chat", async () => {
  const { source, asked } = phones({ missing: "helper" })
  const { onBeside } = await show(source)
  await press("Start iPhone 17")
  expect(host.textContent).toContain("Getting it ready")
  for (let steps = 0; steps < 16; steps += 1) await pass(500)
  expect(asked).toEqual(["install helper", "start 17"])
  expect(screen().getAttribute("aria-label")).toBe("Screen of iPhone 17")
  expect(onBeside).toHaveBeenCalledTimes(1)
  expect(onBeside.mock.calls[0]?.[0]).toMatchObject({ phoneId: "17", name: "iPhone 17" })
})

it("[SIMVIEW-004|test|start-failed] says why it didn't start and offers Start again", async () => {
  const { source } = phones()
  await show({
    ...source,
    start: async () => ({ ok: false, why: "failed", words: "Not enough memory" }),
  })
  await press("Start iPhone 17")
  await pass(0)
  expect(host.textContent).toContain("The phone didn’t start. Not enough memory")
  expect(the("Start iPhone 17")).toBeDefined()
})

it("[SIMVIEW-002|test|goes-on-by-itself] names what is missing and goes on when it is there", async () => {
  let listed: PhonesListed = { phones: [], missing: "xcode" }
  const { source } = phones()
  await show({ ...source, list: async () => ({ ok: true, value: listed }) })
  expect(host.textContent).toContain("Simulators come with Xcode")
  expect(the("Get Xcode")?.getAttribute("href")).toContain("apps.apple.com")
  listed = { phones: [] }
  await pass(4_000)
  expect(the("Start iPhone")).toBeDefined()
})

it("[SIMVIEW-003|test|download,cancel] downloads iOS after a press, shows how far it is, and can be cancelled", async () => {
  const { source, asked } = phones({ phones: [], missing: "system" })
  await show(source)
  await pass(4_000)
  expect(asked).toEqual([])
  await press("Download")
  await pass(1_400)
  const bar = host.querySelector("[role=progressbar]")
  expect(Number(bar?.getAttribute("aria-valuenow"))).toBeGreaterThan(0)
  await press("Cancel")
  expect(the("Download")).toBeDefined()
  expect(asked).toEqual(["install system"])
})

it("[SIMVIEW-006|test|opened-again,gives-up,closed] opens a broken picture again, then only when asked, and closes it with the view", async () => {
  const { source, readers } = phones(on("17"))
  await show(source, "17")
  const latest = () => {
    const last = readers.at(-1)
    if (!last) throw new Error("never watched")
    return last
  }
  await act(async () => latest().reader.draw(still))
  expect(screen().dataset.picture).toBe("shown")
  for (const wait of [1_000, 2_000, 4_000]) {
    const before = readers.length
    await act(async () => latest().reader.ended("lost"))
    expect(host.textContent).toContain("Reconnecting")
    await pass(wait - 1)
    expect(readers).toHaveLength(before)
    await pass(1)
    expect(readers).toHaveLength(before + 1)
  }
  await act(async () => latest().reader.ended("lost"))
  await pass(20_000)
  expect(readers).toHaveLength(4)
  await press("Try again")
  expect(readers.map(({ closed }) => closed)).toEqual([true, true, true, true, false])
  await act(async () => root.render(null))
  expect(latest().closed).toBe(true)
})

it("[SIMVIEW-007|test|tap,in-order] sends taps and letters one at a time in the order they were made", async () => {
  const { source, readers, inputs } = phones(on("17"))
  let finish = () => {}
  await show(
    {
      ...source,
      input: async (phoneId, input) => {
        await source.input(phoneId, input)
        await new Promise<void>((resolve) => (finish = resolve))
        return { ok: true, value: undefined }
      },
    },
    "17",
  )
  await act(async () => readers[0]?.reader.draw(still))
  const target = screen()
  target.getBoundingClientRect = () =>
    ({ left: 0, top: 0, width: 100, height: 200 }) as DOMRect
  const pointer = (type: string) =>
    target.dispatchEvent(
      new PointerEvent(type, {
        bubbles: true,
        isPrimary: true,
        clientX: 50,
        clientY: 50,
      }),
    )
  const key = (name: string) =>
    target.dispatchEvent(new KeyboardEvent("keydown", { key: name, bubbles: true }))
  await act(async () => {
    pointer("pointerdown")
    now = 90
    pointer("pointerup")
    key("h")
    key("i")
    key("Enter")
  })
  const tap = { kind: "tap", at: { x: 5_000, y: 2_500 } }
  expect(inputs).toEqual([tap])
  await act(async () => finish())
  await act(async () => finish())
  expect(inputs).toEqual([
    tap,
    { kind: "type", text: "hi" },
    { kind: "press", button: "return" },
  ])
})

it("[SIMVIEW-008|test|buttons] presses Home and Lock", async () => {
  const { source, inputs } = phones(on("17"))
  await show(source, "17")
  await press("Home")
  await press("Lock or wake")
  expect(inputs).toEqual([
    { kind: "press", button: "home" },
    { kind: "press", button: "side" },
  ])
})

it("[SIMVIEW-008|test|turned-off] turns the phone off from its menu and says so to the chat", async () => {
  const { source } = phones(on("17"))
  const { onTurnedOff } = await show(source, "17")
  const menu = host.querySelector<HTMLElement>(".phone-menu-button")
  await act(async () =>
    menu?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })),
  )
  await pass(0)
  await press("Turn off")
  await pass(0)
  expect(onTurnedOff).toHaveBeenCalledExactlyOnceWith("17")
  expect(the("Start iPhone 17")).toBeDefined()
})

it("[SIMVIEW-005|test|picked] puts a phone that is on beside the chat once, and not again after the person took it away", async () => {
  const { source } = phones(on("17"))
  const { onBeside, draw } = await show(source)
  expect(onBeside).toHaveBeenCalledTimes(1)
  await draw("17")
  await draw(undefined)
  await pass(9_000)
  expect(onBeside).toHaveBeenCalledTimes(1)
})
