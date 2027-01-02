// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../clock"
import type {
  Answered,
  DrawPictures,
  PictureReader,
  SimulatorsSource,
} from "../application/ports"
import type { AgentUse } from "../model/agent-touch"
import type { Look } from "../model/look"
import type { PhoneInput } from "../model/phone-inputs"
import type { PhonesListed } from "../model/phones"
import { sampleSimulators } from "../testing"
import { SimulatorView } from "./simulator-view"

let root: Root
let host: HTMLDivElement
let now = 0
let drawing: Parameters<DrawPictures>[1] | undefined
const films: { turns: number[]; isEnded: boolean; onFull: () => void }[] = []
let canFilm = true

beforeEach(() => {
  vi.useFakeTimers()
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  now = 0
  films.length = 0
  canFilm = true
  host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => {
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur()
  })
  await act(async () => root.unmount())
  host.remove()
  vi.restoreAllMocks()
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

async function show(
  source: SimulatorsSource,
  beside?: string,
  isPut = true,
  onPhoto?: (photo: File) => string,
  onPointed?: (words: string) => string,
) {
  const onBeside = vi.fn(async () => isPut)
  const onTurnedOff = vi.fn()
  const draw = (at: string | undefined, isChatKnown = true, agentUse?: AgentUse) =>
    act(async () =>
      root.render(
        <ClockProvider now={() => now} elapsed={() => now}>
          <SimulatorView
            here={{
              source,
              draw: (_, wanted) => {
                drawing = wanted
                return {
                  draw: async () => {},
                  photo: async () => new Blob(["png"], { type: "image/png" }),
                  film: (turn, _, onFull) => {
                    if (!canFilm) return undefined
                    const film = { turns: [turn], isEnded: false, onFull }
                    films.push(film)
                    return {
                      draw: (next) => void film.turns.push(next),
                      end: async () => {
                        film.isEnded = true
                        return new Blob(["mp4"], { type: "video/mp4" })
                      },
                    }
                  },
                  close: () => {},
                }
              },
            }}
            isChatKnown={isChatKnown}
            beside={at}
            agentUse={agentUse}
            onBeside={onBeside}
            onTurnedOff={onTurnedOff}
            onPhoto={onPhoto}
            onPointed={onPointed}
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
  expect(onBeside).toHaveBeenCalledWith(
    expect.objectContaining({ phoneId: "17", name: "iPhone 17" }),
  )
})

it("[SIMVIEW-004|test|start-failed] says why it didn't start and offers Start again", async () => {
  const { source } = phones()
  await show({
    ...source,
    start: async () => ({ ok: false, why: "failed", words: "Not enough memory" }),
  })
  await press("Start iPhone 17")
  await pass(0)
  expect(host.querySelector(".phone-trouble")?.textContent).toBe("The phone didn’t start")
  expect(host.querySelector(".phone-reason")?.textContent).toBe("Not enough memory")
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

it("[SIMVIEW-007|test|follows,in-order] sends touches and letters one at a time in the order they were made", async () => {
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
    pointer("pointermove")
    pointer("pointermove")
    pointer("pointerup")
    key("h")
    key("i")
    key("Enter")
  })
  const touch = {
    kind: "touch",
    touchId: "touch-1",
    step: 0,
    at: { x: 5_000, y: 2_500 },
    isLifted: false,
  }
  expect(inputs).toEqual([touch])
  const mark = host.querySelector<HTMLElement>(".phone-finger")
  expect([mark?.style.left, mark?.style.top]).toEqual(["50%", "25%"])
  await act(async () => finish())
  await act(async () => finish())
  await act(async () => finish())
  expect(inputs).toEqual([
    touch,
    { ...touch, step: 3, isLifted: true },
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

const two = (seventeen: "on" | "off", sixteen: "on" | "off"): PhonesListed => ({
  phones: [
    { phoneId: "17", name: "iPhone 17", system: "iOS 27.0", power: seventeen },
    { phoneId: "16", name: "iPhone 16", system: "iOS 27.0", power: sixteen },
  ],
})
const menuItem = async (name: string) => {
  const menu = host.querySelector<HTMLElement>(".phone-menu-button")
  await act(async () =>
    menu?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })),
  )
  await pass(0)
  const found = [...document.querySelectorAll<HTMLElement>("[role^=menuitem]")].find(
    (each) => each.textContent?.startsWith(name),
  )
  if (!found) throw new Error(`no ${name} in: ${document.body.textContent}`)
  await act(async () => found.click())
  await pass(500)
  await act(async () => menu?.focus())
}
function later<Value>() {
  let finish: (value: Value) => void = () => {}
  const value = new Promise<Value>((resolve) => (finish = resolve))
  return { value, finish }
}
const done = { ok: true, value: undefined } as const

it("[SIMVIEW-004|test|start-failed] a press of Start after a failed install waits for the new one", async () => {
  const { source } = phones()
  const failed: PhonesListed = {
    ...two("off", "off"),
    missing: "helper",
    install: { part: "helper", failed: "No network" },
  }
  let listed = failed
  const accepted = later<typeof done>()
  const start = vi.fn(async () => {
    listed = two("on", "off")
    return done
  })
  await show({
    ...source,
    list: async () => ({ ok: true, value: listed }),
    install: () => accepted.value,
    start,
  })
  await press("Start iPhone 17")
  await pass(2_500)
  expect(host.textContent).toContain("Getting it ready")
  listed = { ...failed, install: { part: "helper", percent: 10 } }
  await act(async () => accepted.finish(done))
  await pass(1_000)
  expect(host.textContent).toContain("Getting it ready")
  listed = two("off", "off")
  await pass(2_000)
  expect(start).toHaveBeenCalledExactlyOnceWith("17")
  expect(screen()).toBeDefined()
})

it("[SIMVIEW-008|test|late-answer] a list asked before the phone was turned off doesn't bring it back", async () => {
  const { source } = phones()
  const slow = later<{ ok: true; value: PhonesListed }>()
  let isSlow = false
  let listed = two("on", "off")
  const { onBeside, onTurnedOff, draw } = await show(
    {
      ...source,
      list: () => (isSlow ? slow.value : Promise.resolve({ ok: true, value: listed })),
      stop: async () => {
        listed = two("off", "off")
        return done
      },
    },
    "17",
  )
  isSlow = true
  await pass(4_000)
  isSlow = false
  await menuItem("Turn off")
  await pass(0)
  await draw(undefined)
  await act(async () => slow.finish({ ok: true, value: two("on", "off") }))
  expect(the("Start iPhone 17")).toBeDefined()
  expect(onTurnedOff).toHaveBeenCalledTimes(1)
  expect(onBeside).not.toHaveBeenCalled()
})

it("[SIMVIEW-008|test|another-picked] turning one phone off leaves another that was picked meanwhile beside the chat", async () => {
  const { source } = phones()
  const stopped = later<typeof done>()
  const { onBeside, onTurnedOff } = await show(
    {
      ...source,
      list: async () => ({ ok: true, value: two("on", "on") }),
      stop: () => stopped.value,
    },
    "17",
  )
  await menuItem("Turn off")
  await menuItem("iPhone 16")
  await pass(0)
  expect(onBeside).toHaveBeenCalledWith(expect.objectContaining({ phoneId: "16" }))
  await act(async () => stopped.finish(done))
  await pass(0)
  expect(onTurnedOff).toHaveBeenCalledExactlyOnceWith("17")
})

it("[SIMVIEW-005|test|chat-first] waits until the chat is known before it chooses a phone", async () => {
  const { source } = phones(two("off", "on"))
  const list = vi.fn(source.list)
  const { onBeside, draw } = await show({ ...source, list }, "17")
  await draw(undefined, false)
  onBeside.mockClear()
  list.mockClear()
  await act(async () => root.render(null))
  await draw(undefined, false)
  await pass(4_000)
  expect(list).not.toHaveBeenCalled()
  await draw("17")
  await pass(0)
  expect(the("Start iPhone 17")).toBeDefined()
  expect(onBeside).not.toHaveBeenCalled()
})

it("[SIMVIEW-005|test|not-put] says so when the phone couldn't be put beside the chat", async () => {
  const { source } = phones(on("17"))
  await show(source, undefined, false)
  await pass(0)
  expect(host.textContent).toContain("The phone couldn’t be put beside this chat")
})

it("[SIMVIEW-005|test|placed-late] stays on the phone that was picked when the one placed before it arrives", async () => {
  const { source } = phones(two("on", "off"))
  const { onBeside, draw } = await show(source, undefined)
  await pass(0)
  expect(onBeside).toHaveBeenCalledTimes(1)
  await menuItem("iPhone 16")
  await draw("17")
  await pass(0)
  expect(the("Start iPhone 16")).toBeDefined()
  expect(onBeside).toHaveBeenCalledTimes(1)
})

it("[SIMVIEW-005|test|closed-first] closes one phone's picture before it opens another's", async () => {
  const { source, readers } = phones(two("on", "on"))
  await show(source, "17")
  await menuItem("iPhone 16")
  expect(readers.map(({ phoneId, closed }) => [phoneId, closed])).toEqual([
    ["17", true],
    ["16", false],
  ])
})

it("[SIMVIEW-007|test|held-key] a held key stops when it is let go, and a long paste is refused", async () => {
  const { source, inputs } = phones(on("17"))
  let finish = () => {}
  await show(
    {
      ...source,
      input: async (phoneId, input) => {
        await source.input(phoneId, input)
        await new Promise<void>((resolve) => (finish = resolve))
        return done
      },
    },
    "17",
  )
  const held = (repeat: boolean) =>
    screen().dispatchEvent(
      new KeyboardEvent("keydown", { key: "Backspace", bubbles: true, repeat }),
    )
  await act(async () => {
    held(false)
    for (let times = 0; times < 30; times += 1) held(true)
  })
  await act(async () => finish())
  await act(async () => finish())
  await act(async () => finish())
  expect(inputs).toHaveLength(2)
  const paste = new Event("paste", { bubbles: true, cancelable: true })
  Object.assign(paste, { clipboardData: { getData: () => "x".repeat(32_001) } })
  await act(async () => void screen().dispatchEvent(paste))
  expect(host.textContent).toContain("That’s too long to paste")
  expect(inputs).toHaveLength(2)
})

it("[SIMVIEW-004|test|focus] keeps the focus on the phone from Start to its picture", async () => {
  const { source } = phones()
  await show(source)
  the("Start iPhone 17")?.focus()
  await press("Start iPhone 17")
  expect(document.activeElement?.className).toBe("phone-starting")
  await pass(600)
  await pass(0)
  expect(document.activeElement).toBe(screen())
})

const arrow = () => host.querySelector<HTMLElement>("[data-agent-arrow]")
const tapped = (number: number, x: number, y: number): AgentUse => ({
  number,
  tool: "tap",
  sent: [
    { name: "x", value: x },
    { name: "y", value: y },
  ],
})

it("[SIMVIEW-012|test|tap] shows the agent's arrow and a touch where it tapped, and then neither", async () => {
  const { source } = phones(on("17"))
  const { draw } = await show(source, "17")
  await draw("17", true, tapped(1, 5000, 2500))
  expect(arrow()?.style.transform).toBe("translate(50%, 25%)")
  expect(host.querySelector(".phone-touched")).toBeNull()
  await pass(200)
  const touch = host.querySelector<HTMLElement>(".phone-touched")
  expect([touch?.style.left, touch?.style.top]).toEqual(["50%", "25%"])
  await draw("17", true, tapped(2, 1000, 9000))
  expect(arrow()?.style.transform).toBe("translate(10%, 90%)")
  await pass(450)
  await pass(5_900)
  expect(arrow()?.dataset.agentArrow).toBe("resting")
  await pass(150)
  expect(arrow()?.dataset.agentArrow).toBe("leaving")
  await pass(200)
  expect(arrow()).toBeNull()
})

it("[SIMVIEW-012|test|leaves] stays when the window is hidden and shown again", async () => {
  const { source } = phones(on("17"))
  const { draw } = await show(source, "17")
  await draw("17", true, tapped(1, 5000, 2500))
  await pass(200)
  const visibility = vi.spyOn(document, "visibilityState", "get")
  for (const now of ["hidden", "visible"] as const) {
    visibility.mockReturnValue(now)
    await act(async () => document.dispatchEvent(new Event("visibilitychange")))
  }
  visibility.mockRestore()
  expect(arrow()?.dataset.agentArrow).toBe("resting")
})

it("[SIMVIEW-012|test|not-the-past] shows nothing of what the agent did before the view opened", async () => {
  const { source } = phones(on("17"))
  await show(source)
  const { draw } = await show(source)
  await act(async () => root.render(null))
  await draw("17", true, tapped(3, 5000, 2500))
  await pass(300)
  expect(screen()).toBeDefined()
  expect(arrow()).toBeNull()
})

it("[SIMVIEW-004|test|already-on] gets the helper by itself for a phone that is already on, and only then opens its picture", async () => {
  const { source, asked, readers } = phones({ ...on("17"), missing: "helper" })
  await show(source, "17")
  expect(host.textContent).toContain("Getting it ready")
  expect(host.textContent).not.toContain("Starting")
  expect(readers).toHaveLength(0)
  for (let steps = 0; steps < 16; steps += 1) await pass(500)
  expect(asked).toEqual(["install helper"])
  expect(readers).toHaveLength(1)
})

it("[SIMVIEW-004|test|already-on] never says that a phone that is already on is starting, however long its helper takes", async () => {
  const { source } = phones({ ...on("17"), missing: "helper" })
  await show({ ...source, install: () => new Promise(() => {}) }, "17")
  await pass(30_000)
  expect(host.textContent).toContain("Getting it ready")
  expect(host.textContent).not.toContain("tart")
})

it("[SIMVIEW-007|test|finger-stays] a finger that rests is told each second until it is lifted", async () => {
  const { source, readers, inputs } = phones(on("17"))
  await show(source, "17")
  await act(async () => readers[0]?.reader.draw(still))
  const pointer = (type: string) =>
    act(
      async () =>
        void screen().dispatchEvent(
          new PointerEvent(type, { bubbles: true, isPrimary: true }),
        ),
    )
  await pointer("pointerdown")
  await pass(2_000)
  expect(inputs.length).toBeGreaterThanOrEqual(2)
  await pointer("pointercancel")
  const told = inputs.length
  expect(inputs.at(-1)).toMatchObject({ isLifted: true })
  await pass(5_000)
  expect(inputs).toHaveLength(told)
})

const touchGoes = (source: SimulatorsSource, readied: ReturnType<typeof vi.fn>) => ({
  ...source,
  input: async (_: string, input: PhoneInput) =>
    input.kind === "press" && input.button === "home"
      ? done
      : ({ ok: false, why: "touchOff" } as const),
  repair: readied as unknown as SimulatorsSource["repair"],
})

it("[SIMVIEW-024|test|checked-first,says-so] checks a phone that is on before it opens its picture, and says what it does until there is one", async () => {
  const { source, readers } = phones(on("17"))
  const checked = later<typeof done>()
  const repair = vi.fn(() => checked.value)
  await show({ ...source, repair }, "17")
  expect(repair).toHaveBeenCalledExactlyOnceWith("17")
  expect(host.textContent).toContain("Getting it ready")
  expect(host.querySelector("[role=application]")).toBeNull()
  expect(readers).toHaveLength(0)
  await act(async () => checked.finish(done))
  expect(readers).toHaveLength(1)
  expect(host.textContent).toContain("Getting the picture")
  await act(async () => readers[0]?.reader.draw(still))
  expect(host.querySelector(".phone-starting")).toBeNull()
})

it("[SIMVIEW-024|test|says-so] says that the first picture can take longer once it does", async () => {
  const { source, readers } = phones(on("17"))
  await show(source, "17")
  expect(host.textContent).toContain("Getting the picture")
  expect(host.textContent).not.toContain("half a minute")
  now += 15_000
  await pass(5_000)
  expect(host.textContent).toContain("This can take half a minute")
  await act(async () => readers[0]?.reader.draw(still))
  expect(host.textContent).not.toContain("half a minute")
})

it("[SIMVIEW-024|test|checked-first] turns a phone on, then checks it, one after the other", async () => {
  const { source } = phones()
  const did: string[] = []
  await show({
    ...source,
    start: async (phoneId) => {
      did.push("start")
      return source.start(phoneId)
    },
    repair: async () => {
      did.push("check")
      return done
    },
  })
  await press("Start iPhone 17")
  expect(did).toEqual(["start"])
  expect(host.textContent).toContain("Starting")
  await pass(600)
  expect(did).toEqual(["start", "check"])
})

it("[SIMVIEW-024|test|not-ready] says why a phone could not be made ready and tries again after a press", async () => {
  const { source, readers } = phones(on("17"))
  let isBroken = true
  await show(
    {
      ...source,
      repair: async () =>
        isBroken ? { ok: false, why: "failed", words: "No helper" } : done,
    },
    "17",
  )
  expect(host.textContent).toContain("No helper")
  expect(readers).toHaveLength(0)
  isBroken = false
  await press("Start iPhone 17")
  await pass(600)
  expect(readers).toHaveLength(1)
})

it("[SIMVIEW-013|test|by-itself] brings touch back by itself when it is switched off, with the focus on the phone", async () => {
  const { source, readers } = phones(on("17"))
  const back = later<typeof done>()
  const readied = vi.fn(async () => done).mockImplementationOnce(async () => done)
  await show(touchGoes(source, readied), "17")
  await act(async () => readers[0]?.reader.draw(still))
  readied.mockImplementationOnce(() => back.value)
  await press("Lock or wake")
  expect(readied).toHaveBeenCalledTimes(2)
  expect(host.textContent).toContain("Bringing touch back")
  expect(readers[0]?.closed).toBe(true)
  await act(async () => back.finish(done))
  expect(readers).toHaveLength(2)
  expect(document.activeElement).toBe(screen())
})

it("[SIMVIEW-013|test|gives-up] stops after the third time and says what to do", async () => {
  const { source } = phones(on("17"))
  const readied = vi.fn(async () => done)
  await show(touchGoes(source, readied), "17")
  await press("Lock or wake")
  await press("Lock or wake")
  await press("Lock or wake")
  expect(readied).toHaveBeenCalledTimes(3)
  expect(host.textContent).toContain("Another app keeps switching touch off")
  expect(host.textContent).toContain("Device Hub")
  await press("Start iPhone 17")
  await pass(600)
  expect(readied).toHaveBeenCalledTimes(4)
})

const duo = {
  phones: [
    {
      phoneId: "duo",
      name: "My folding phone",
      system: "iOS 27.0",
      power: "on" as const,
      model: { name: "iPhone Duo", width: 1_398, height: 2_034, folds: true },
    },
  ],
}
const holds = (hinge: number) =>
  ({ kind: "held", held: { turn: 0, orientation: "portrait", hinge } }) as const
const percent = () => host.querySelector(".phone-fold-percent")?.textContent

it("[SIMVIEW-014|test|slides] folds with the slider, and goes back to what the phone says once it has answered", async () => {
  const { source, readers, inputs } = phones(duo)
  await show(source, "duo")
  await act(async () => readers[0]?.reader.draw(holds(0)))
  expect(percent()).toBe("0%")
  const slider = host.querySelector<HTMLInputElement>("[type=range]")
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      slider,
      "92",
    )
    slider?.dispatchEvent(new Event("input", { bubbles: true }))
  })
  expect(slider?.value).toBe("92")
  expect(inputs).toEqual([])
  await pass(400)
  expect(inputs.length).toBeGreaterThan(3)
  expect(inputs.at(-1)).toEqual({ kind: "fold", degrees: 92 })
  expect(percent()).toBe("51%")
  await act(async () => readers[0]?.reader.draw(holds(40)))
  expect(percent()).toBe("51%")
  await act(async () => readers[0]?.reader.draw(holds(92)))
  await pass(500)
  await act(async () => readers[0]?.reader.draw(holds(12)))
  expect(percent()).toBe("51%")
  await pass(500)
  await act(async () => readers[0]?.reader.draw(holds(92)))
  await pass(500)
  await pass(500)
  await act(async () => readers[0]?.reader.draw(holds(36)))
  expect(percent()).toBe("20%")
})

it("[SIMVIEW-014|test|off] measures a folding phone chosen after one that doesn't fold", async () => {
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(400)
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(700)
  const leaf = () =>
    host.querySelector<HTMLElement>(".phone-fold")?.style.getPropertyValue("--fold-leaf")
  const { draw } = await show(phones().source, "17")
  expect(leaf()).toBeUndefined()
  for (const at of ["duo", "17", "duo"]) await draw(at)
  expect(Number.parseFloat(leaf() ?? "0")).toBeGreaterThan(100)
})

it("[SIMVIEW-014|test|refused] shows how the phone really is when it never folds", async () => {
  const { source, readers } = phones(duo)
  await show({ ...source, input: async () => ({ ok: false, why: "failed" }) }, "duo")
  await act(async () => readers[0]?.reader.draw(holds(180)))
  document.documentElement.dataset.motion = "reduced"
  await press("Closed")
  delete document.documentElement.dataset.motion
  expect(percent()).toBe("0%")
  await pass(4_000)
  expect(percent()).toBe("100%")
})

it("[SIMVIEW-014|test|bends] bends to a pose and presses its button in", async () => {
  const { source, readers, inputs } = phones(duo)
  await show(source, "duo")
  await act(async () => readers[0]?.reader.draw(holds(0)))
  await press("Book")
  const pressed = () =>
    ["Closed", "Book", "Open"].filter(
      (name) => the(name)?.getAttribute("aria-pressed") === "true",
    )
  expect(pressed()).toEqual(["Book"])
  await pass(200)
  expect(pressed()).toEqual(["Book"])
  await pass(800)
  expect(inputs.at(-1)).toEqual({ kind: "fold", degrees: 130 })
  expect(inputs.length).toBeGreaterThan(3)
  expect(pressed()).toEqual(["Book"])
})

it("[SIMVIEW-014|test|lit-side] turns to the screen that is lit when the bend alone would hide it", async () => {
  const outer = { width: 1_398, height: 2_034 }
  const inner = { width: 2_853, height: 2_007 }
  const bent = () => host.querySelector(".phone-fold")?.getAttribute("data-bent")
  const { source, readers } = phones(duo)
  await show(source, "duo")
  const lights = (size: typeof outer) => act(async () => drawing?.onSize(size))
  const tells = (hinge: number) => act(async () => readers[0]?.reader.draw(holds(hinge)))
  const settles = async () => {
    for (let steps = 0; steps < 25; steps += 1) await pass(100)
  }
  const dark = () => host.querySelector(".phone-fold")?.getAttribute("data-lit")
  await lights(outer)
  await tells(104)
  expect(dark()).toBeNull()
  const slider = host.querySelector("[type=range]")
  await act(async () => {
    slider?.dispatchEvent(new Event("pointerdown", { bubbles: true }))
  })
  await settles()
  expect(bent()).toBe("spread")
  await act(async () => void window.dispatchEvent(new Event("pointerup")))
  await pass(900)
  expect(bent()).toBe("spread")
  await settles()
  expect(bent()).toBe("shut")
  expect(percent()).toBe("58%")
  expect(dark()).toBe("outside")
  await lights(inner)
  await settles()
  expect(bent()).toBe("spread")
  await tells(28)
  await settles()
  expect(bent()).toBe("spread")
  await lights(outer)
  await settles()
  expect(bent()).toBe("shut")
  await tells(180)
  await settles()
  expect(bent()).toBe("spread")
})

it("[SIMVIEW-014|test|lit-side] stays at Book while the inner picture is on its way, and turns when iOS keeps the outer one lit", async () => {
  const { source, readers } = phones(duo)
  await show(source, "duo")
  const fold = () => host.querySelector(".phone-fold")
  await act(async () => readers[0]?.reader.draw(holds(0)))
  await act(async () => drawing?.onSize({ width: 1_398, height: 2_034 }))
  await press("Book")
  await pass(600)
  await act(async () => readers[0]?.reader.draw(holds(130)))
  for (let steps = 0; steps < 12; steps += 1) await pass(100)
  expect(fold()?.getAttribute("data-bent")).toBe("spread")
  expect(fold()?.getAttribute("data-lit")).toBeNull()
  for (let steps = 0; steps < 25; steps += 1) await pass(100)
  expect(fold()?.getAttribute("data-bent")).toBe("shut")
  expect(percent()).toBe("72%")
})

it("[SIMVIEW-014|test|only-folding] has no fold buttons on a phone that doesn't fold", async () => {
  await show(phones(on("17")).source, "17")
  expect(the("Rotate")).toBeDefined()
  expect(the("Open")).toBeUndefined()
  expect(host.querySelector("[type=range]")).toBeNull()
})

it("[SIMVIEW-015|test|turns] turns the phone and draws it as it is held", async () => {
  const { source, readers, inputs } = phones(on("17"))
  await show(source, "17")
  await press("Rotate")
  expect(inputs).toEqual([{ kind: "turn", to: "landscape_left" }])
  const held = { turn: 90, orientation: "landscape_left" } as const
  await act(async () => readers[0]?.reader.draw({ kind: "held", held }))
  expect(
    host
      .querySelector<HTMLElement>(".phone-body")
      ?.style.getPropertyValue("--phone-roll"),
  ).toBe("90deg")
  await press("Rotate")
  expect(inputs.at(-1)).toEqual({ kind: "turn", to: "portrait_upside_down" })
})

it("[SIMVIEW-015|test|as-held] keeps the shape of the last picture while the phone is off", async () => {
  const { source, readers } = phones(on("17"))
  await show(source, "17")
  const wide = () =>
    host
      .querySelector<HTMLElement>(".phone-body")
      ?.style.getPropertyValue("--phone-width")
  await act(async () => readers[0]?.reader.draw(still))
  await act(async () => drawing?.onSize({ width: 2_622, height: 1_206 }))
  expect(wide()).toBe("2622")
  await menuItem("Turn off")
  await pass(600)
  expect(the("Start iPhone 17")).toBeDefined()
  expect(wide()).toBe("2622")
})

it("[SIMVIEW-016|test|added,refused] puts a picture of the phone in the message and says what became of it", async () => {
  const { source, readers } = phones(on("17"))
  const onPhoto = vi.fn((_: File) => "Added to your message")
  await show(source, "17", true, onPhoto)
  const name = "Add a screenshot to the message"
  expect(the(name)).toHaveProperty("disabled", true)
  await act(async () => readers[0]?.reader.draw(still))
  await press(name)
  await pass(0)
  expect(onPhoto.mock.lastCall?.[0]).toMatchObject({
    name: "iPhone 17.png",
    type: "image/png",
  })
  expect(host.querySelector(".phone-trouble")?.textContent).toBe("Added to your message")
  await pass(5_000)
  expect(host.querySelector(".phone-trouble")?.textContent).toBe("")
  onPhoto.mockReturnValueOnce("An image can be 5 MiB at most.")
  await press(name)
  await pass(0)
  expect(host.querySelector(".phone-trouble")?.textContent).toBe(
    "An image can be 5 MiB at most.",
  )
})

it("[SIMVIEW-022|test|added,refused] records the phone until it is stopped and puts the video in the message", async () => {
  const { source, readers } = phones(on("17"))
  const onPhoto = vi.fn((_: File) => "Added to your message")
  await show(source, "17", true, onPhoto)
  const name = "Record a video for the message"
  expect(the(name)).toHaveProperty("disabled", true)
  await act(async () => readers[0]?.reader.draw(still))
  await press(name)
  now = 7_000
  await pass(100)
  expect(host.querySelector(".phone-recording")?.textContent).toBe("Recording 0:07")
  expect(films[0]?.turns.length).toBeGreaterThan(2)
  expect(onPhoto).not.toHaveBeenCalled()
  await press("Stop recording")
  await pass(0)
  expect(onPhoto.mock.lastCall?.[0]).toMatchObject({
    name: "iPhone 17.mp4",
    type: "video/mp4",
  })
  expect(host.querySelector(".phone-trouble")?.textContent).toBe("Added to your message")
  expect(the(name)).toBeDefined()
  await press(name)
  expect(host.querySelector(".phone-recording")?.textContent).toBe("Recording 0:00")
  await press("Stop recording")
  await pass(0)
  onPhoto.mockClear()
  canFilm = false
  await press(name)
  expect(host.querySelector(".phone-trouble")?.textContent).toBe(
    "Couldn’t record the phone",
  )
  expect(onPhoto).not.toHaveBeenCalled()
})

it("[SIMVIEW-022|test|ends-by-itself] ends after three minutes, also while the window is hidden, and keeps what it has when the phone goes away", async () => {
  const { source, readers } = phones(on("17"))
  const onPhoto = vi.fn((_: File) => "Added to your message")
  await show(source, "17", true, onPhoto)
  await act(async () => readers[0]?.reader.draw(still))
  await press("Record a video for the message")
  const visible = vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden")
  document.dispatchEvent(new Event("visibilitychange"))
  await pass(179_000)
  expect(films[0]?.isEnded).toBe(false)
  await pass(1_000)
  expect(films[0]?.isEnded).toBe(true)
  visible.mockRestore()
  document.dispatchEvent(new Event("visibilitychange"))
  expect(onPhoto).toHaveBeenCalledTimes(1)
  await press("Record a video for the message")
  await act(async () => root.render(null))
  await pass(0)
  expect(films[1]?.isEnded).toBe(true)
  expect(onPhoto).toHaveBeenCalledTimes(2)
})

it("[SIMVIEW-022|test|fits-a-message] ends sooner when the video is as large as a message can carry", async () => {
  const { source, readers } = phones(on("17"))
  const onPhoto = vi.fn((_: File) => "Added to your message")
  await show(source, "17", true, onPhoto)
  await act(async () => readers[0]?.reader.draw(still))
  await press("Record a video for the message")
  await act(async () => films[0]?.onFull())
  expect(films[0]?.isEnded).toBe(true)
  expect(onPhoto).toHaveBeenCalledTimes(1)
  expect(the("Record a video for the message")).toBeDefined()
})

const things = [
  { role: "button", label: "Tides", x: 1_000, y: 2_000, width: 8_000, height: 1_000 },
  { role: "button", label: "Units", x: 1_000, y: 3_000, width: 8_000, height: 1_000 },
]
const pointName = "Point at something for the message"
const told = () => host.querySelector(".phone-trouble")?.textContent
const outlined = () => host.querySelector<HTMLElement>(".phone-pointed")?.style.top

async function pointing(read: SimulatorsSource["things"]) {
  const { source, readers, inputs } = phones(on("17"))
  const onPointed = vi.fn((_: string) => "Added to your message")
  await show({ ...source, things: read }, "17", true, undefined, onPointed)
  expect(the(pointName)).toHaveProperty("disabled", true)
  await act(async () => readers[0]?.reader.draw(still))
  screen().getBoundingClientRect = () =>
    ({ left: 0, top: 0, width: 100, height: 100 }) as DOMRect
  const pointer = (type: string, clientY: number) =>
    act(async () => {
      screen().dispatchEvent(
        new PointerEvent(type, { bubbles: true, isPrimary: true, clientX: 50, clientY }),
      )
    })
  const key = (name: string) =>
    act(async () => {
      screen().dispatchEvent(new KeyboardEvent("keydown", { key: name, bubbles: true }))
    })
  await press(pointName)
  return { onPointed, inputs, pointer, key }
}

it("[SIMVIEW-023|test|added,no-touch] names what is under the pointer, puts it in the message with a click, and leaves the phone alone", async () => {
  const { onPointed, inputs, pointer } = await pointing(async () => ({
    ok: true,
    value: { items: things, complete: true },
  }))
  expect(the(pointName)?.getAttribute("aria-pressed")).toBe("true")
  expect(told()).toBe("Click something")
  await pointer("pointermove", 25)
  expect(told()).toBe("“Tides” button")
  expect(outlined()).toBe("max(4px, 20%)")
  await pointer("pointerdown", 35)
  await pointer("pointerup", 35)
  expect(onPointed.mock.calls).toEqual([
    [
      "“Units” button on the iPhone 17 simulator\nAt x 5000, y 3500, in ten-thousandths of the screen",
    ],
  ])
  expect(told()).toBe("Added to your message")
  expect(outlined()).toBeUndefined()
  expect(the(pointName)?.getAttribute("aria-pressed")).toBe("false")
  expect(inputs).toEqual([])
})

it("[SIMVIEW-023|test|by-keys] goes from thing to thing with the arrows, takes one with return, and leaves with escape", async () => {
  const { onPointed, inputs, key } = await pointing(async () => ({
    ok: true,
    value: { items: things, complete: true },
  }))
  expect(document.activeElement).toBe(screen())
  await key("ArrowDown")
  await key("ArrowDown")
  expect(told()).toBe("“Units” button")
  await key("h")
  await act(async () => {
    the("Light, dark and text size")?.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", bubbles: true }),
    )
  })
  const menu = () => document.querySelector("[role=menu]")
  await act(async () => {
    menu()?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))
  })
  expect(menu()).toBeNull()
  expect(the(pointName)?.getAttribute("aria-pressed")).toBe("true")
  await key("Escape")
  expect(told()).toBe("")
  expect(onPointed).not.toHaveBeenCalled()
  await press(pointName)
  await act(async () => {
    document.body.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
    )
  })
  expect(the(pointName)?.getAttribute("aria-pressed")).toBe("false")
  await press(pointName)
  await key("ArrowDown")
  await key("Enter")
  expect(onPointed.mock.lastCall?.[0]).toContain("“Tides” button")
  expect(inputs).toEqual([])
})

it("[SIMVIEW-023|test|read-again,at-the-click,unread] reads the screen again, at once with a click too, and means what is there then, or the place when it can't be read", async () => {
  const reads: ((read: Awaited<ReturnType<SimulatorsSource["things"]>>) => void)[] = []
  const { onPointed, pointer } = await pointing(
    () => new Promise((answer) => reads.push(answer)),
  )
  const reading = (number: number, items = things) =>
    act(async () => reads[number]?.({ ok: true, value: { items, complete: true } }))
  await pointer("pointerdown", 25)
  await reading(0)
  expect(onPointed).not.toHaveBeenCalled()
  await reading(1)
  expect(onPointed.mock.lastCall?.[0]).toContain("“Tides” button")
  await press(pointName)
  await reading(2)
  await pointer("pointermove", 25)
  await pass(1_000)
  await pass(3_000)
  expect(reads).toHaveLength(4)
  await reading(3, things.slice(1))
  expect(told()).toBe("This place")
  await pointer("pointermove", 35)
  expect(told()).toBe("“Units” button")
  await pointer("pointerdown", 35)
  await pointer("pointermove", 5)
  expect(told()).toBe("“Units” button")
  await reading(
    4,
    things.map((thing) => ({ ...thing, label: "Reminders" })),
  )
  expect(onPointed.mock.lastCall?.[0]).toContain("“Reminders” button")
  await press(pointName)
  await reading(5)
  await pointer("pointerdown", 35)
  await act(async () => reads[6]?.({ ok: false, why: "failed" }))
  expect(onPointed.mock.lastCall?.[0]).toContain("A place on the iPhone 17 simulator")
})

it("[SIMVIEW-023|test|cut-short] says it may mean something smaller when not all of the screen was told", async () => {
  const { onPointed, pointer } = await pointing(async () => ({
    ok: true,
    value: { items: things, complete: false },
  }))
  await pointer("pointermove", 25)
  expect(told()).toBe("“Tides” button, or something in it")
  await pointer("pointerdown", 22)
  expect(onPointed.mock.lastCall?.[0]).toBe(
    "“Tides” button, or something in it, on the iPhone 17 simulator\nAt x 5000, y 2200, in ten-thousandths of the screen",
  )
})

it("[SIMVIEW-018|test|reads,marks,refused] marks how the phone looks each time the menu opens, and says a change it didn't take", async () => {
  const { source } = phones(on("17"))
  const [first, again] = [later<Answered<Look>>(), later<Answered<Look>>()]
  let asked = 0
  const wanted: Look[] = []
  await show(
    {
      ...source,
      look: () => (asked++ ? again : first).value,
      setLook: async (_, look) => {
        wanted.push(look)
        return { ok: false, why: "failed" }
      },
    },
    "17",
  )
  const marked = () =>
    [...document.querySelectorAll("[role=menuitemradio][aria-checked=true]")].map(
      (each) => each.textContent,
    )
  const open = async () => {
    const button = the("Light, dark and text size")
    await act(async () => {
      button?.focus()
      button?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
    })
    await pass(0)
  }
  await open()
  expect(marked()).toEqual([])
  await act(async () =>
    first.finish({
      ok: true,
      value: { appearance: "dark", textSize: "extra_large" },
    }),
  )
  expect(marked()).toEqual(["Dark", "Standard"])
  await act(async () =>
    [...document.querySelectorAll<HTMLElement>("[role=menuitemradio]")][0]?.click(),
  )
  await pass(500)
  expect(wanted).toEqual([{ appearance: "light" }])
  expect(host.querySelector(".phone-trouble")?.textContent).toBe(
    "The phone didn’t change its look",
  )
  await open()
  expect(marked()).toEqual([])
})

it("[SIMVIEW-018|test|refused] keeps what an earlier phone answers off the phone shown now", async () => {
  const both = [...on("17").phones, ...on("16").phones]
  const { source } = phones({ phones: both })
  const asked = later<Answered<Look>>()
  const { draw } = await show({ ...source, look: () => asked.value }, "17")
  const button = the("Light, dark and text size")
  await act(async () => {
    button?.focus()
    button?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
  })
  await draw("16")
  await act(async () => asked.finish({ ok: false, why: "failed" }))
  await pass(0)
  expect(document.querySelector(".phone-trouble")?.textContent).toBe("")
})
