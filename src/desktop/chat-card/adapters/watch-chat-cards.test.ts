// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { chatCardTimes, watchChatCards, type PointedChat } from "./watch-chat-cards"

let shown: PointedChat | null
let watching: ReturnType<typeof watchChatCards>
let surface: HTMLElement

const rowTop = { a: 100, b: 132 } as const
const row = (chat: "a" | "b") => {
  const found = document.querySelector<HTMLElement>(`[data-chat-card="${chat}"]`)
  if (!found) throw new Error(`no row ${chat}`)
  return found
}
const at = (element: Element, box: DOMRect) => (element.getBoundingClientRect = () => box)

const point = (kind: string, target: Element, x: number, y: number, more = {}) =>
  target.dispatchEvent(
    new MouseEvent(kind, { bubbles: true, clientX: x, clientY: y, ...more }),
  )
const move = (target: Element, x: number, y: number) => {
  point("pointerover", target, x, y)
  point("pointermove", target, x, y)
}
const pass = (ms: number) => vi.advanceTimersByTime(ms)
const chatShown = () => shown?.sessionId ?? null
const showA = () => {
  move(row("a"), 60, 114)
  pass(chatCardTimes.restMs)
  expect(chatShown()).toBe("a")
}

beforeEach(() => {
  vi.useFakeTimers()
  document.body.innerHTML = `
    <div id="list">
      <button data-chat-card="a" data-chat-card-place="side"></button>
      <button data-chat-card="b" data-chat-card-place="side"></button>
    </div>
    <div id="away" tabindex="-1"></div>
    <div data-chat-card-surface><button></button></div>`
  for (const chat of ["a", "b"] as const)
    at(row(chat), new DOMRect(8, rowTop[chat], 240, 32))
  surface = document.querySelector<HTMLElement>("[data-chat-card-surface]")!
  at(surface, new DOMRect(256, 94, 304, 91))
  shown = null
  watching = watchChatCards((next) => (shown = next))
})

afterEach(() => {
  watching.stop()
  document.body.innerHTML = ""
  vi.useRealTimers()
})

const away = () => document.querySelector("#away")!

const press = (key: string, more = {}) =>
  (document.activeElement ?? document.body).dispatchEvent(
    new KeyboardEvent("keydown", { bubbles: true, key, ...more }),
  )

describe("which chat has the focus", () => {
  it("[CHATCARD-001|unit|keyed] a key that moves to a chat shows its card", () => {
    for (const key of ["Tab", "ArrowDown", "Home", "j"]) {
      press(key)
      row("a").focus()
      pass(chatCardTimes.restMs)
      expect(chatShown(), key).toBe("a")
      press(key)
      document.querySelector<HTMLElement>("#away")!.focus()
      expect(chatShown(), key).toBeNull()
      pass(1_000)
    }
  })

  it("[CHATCARD-001|unit|returned] focus that a closing dialog gives back shows no card", () => {
    for (const key of ["Escape", "Enter", " "]) {
      press("Tab")
      press(key)
      row("a").focus()
      pass(1_000)
      expect(chatShown(), key).toBeNull()
      row("a").blur()
    }
  })

  it("[CHATCARD-001|unit|returned] nor does focus after a shortcut, which can close Settings", () => {
    for (const held of ["metaKey", "ctrlKey", "altKey"]) {
      press("Tab")
      press(",", { [held]: true })
      row("a").focus()
      pass(1_000)
      expect(chatShown(), held).toBeNull()
      row("a").blur()
    }
  })

  it("[CHATCARD-001|unit|returned] also when the dialog keeps its Escape to itself", () => {
    const keep = (event: Event) => event.stopPropagation()
    press("Tab")
    window.addEventListener("keydown", keep, true)
    press("Escape")
    window.removeEventListener("keydown", keep, true)
    row("a").focus()
    pass(1_000)
    expect(chatShown()).toBeNull()
  })
})

describe("which chat the pointer rests on", () => {
  it("[CHATCARD-001|unit|down] moving straight down swaps the card at once", () => {
    showA()
    move(row("b"), 60, 140)
    expect(shown).toMatchObject({ sessionId: "b", instant: true })
  })

  it("[CHATCARD-001|unit|across] crossing a chat on the way to the card keeps it, resting there swaps it", () => {
    showA()
    move(row("a"), 200, 125)
    move(row("b"), 220, 136)
    expect(chatShown()).toBe("a")
    pass(chatCardTimes.stillMs)
    expect(chatShown()).toBe("b")
  })

  it("[CHATCARD-001|unit|reached] a pointer that reaches the card keeps it", () => {
    showA()
    move(row("a"), 200, 125)
    move(row("b"), 220, 136)
    move(surface, 260, 150)
    pass(1_000)
    expect(chatShown()).toBe("a")
    move(away(), 900, 600)
    pass(chatCardTimes.graceMs)
    expect(shown).toBeNull()
  })

  const closing = {
    Escape: () =>
      document.body.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
      ),
    "a scroll": () => document.querySelector("#list")!.dispatchEvent(new Event("scroll")),
    "a press": () => point("pointerdown", row("a"), 60, 114),
    "a menu": () => point("contextmenu", row("a"), 60, 114),
    "a drag": () => point("dragstart", row("a"), 60, 114),
    "the window losing focus": () => window.dispatchEvent(new Event("blur")),
  }

  it.each(Object.entries(closing))(
    "[CHATCARD-001|unit|closed] %s closes the card, and no late timer opens another",
    (_, close) => {
      showA()
      close()
      expect(shown).toBeNull()
      pass(2_000)
      expect(shown).toBeNull()
      move(row("a"), 200, 125)
      pass(chatCardTimes.restMs)
      if (chatShown() === "a") move(row("b"), 220, 136)
      close()
      pass(2_000)
      expect(shown).toBeNull()
    },
  )

  it("[CHATCARD-001|unit|scrolled] after a scroll the row under the pointer shows its card once the pointer moves", () => {
    showA()
    point("pointerover", row("b"), 60, 114)
    closing["a scroll"]()
    point("pointermove", row("b"), 60, 114)
    pass(1_000)
    expect(shown).toBeNull()
    point("pointermove", row("b"), 64, 116)
    pass(chatCardTimes.restMs - 1)
    expect(shown).toBeNull()
    pass(1)
    expect(chatShown()).toBe("b")
  })

  it("[CHATCARD-001|unit|dismissed] after Escape the same chat shows none until the pointer left it", () => {
    showA()
    closing.Escape()
    point("pointermove", row("a"), 70, 116)
    pass(1_000)
    expect(shown).toBeNull()
    move(away(), 900, 600)
    move(row("a"), 60, 114)
    pass(chatCardTimes.restMs)
    expect(chatShown()).toBe("a")
  })

  it("[CHATCARD-001|unit|uncovered] a chat uncovered when Escape closes the card shows none until the pointer moves", () => {
    showA()
    move(surface, 260, 150)
    closing.Escape()
    move(row("b"), 260, 150)
    pass(1_000)
    expect(shown).toBeNull()
    move(row("b"), 250, 150)
    pass(chatCardTimes.restMs)
    expect(chatShown()).toBe("b")
  })

  it("[CHATCARD-001|unit|gone] a chat that goes away takes its card along", async () => {
    showA()
    row("a").remove()
    await vi.advanceTimersByTimeAsync(0)
    expect(shown).toBeNull()
  })

  it("[CHATCARD-001|unit|menu-open] a row whose menu is open shows none", () => {
    row("a").dataset.state = "open"
    move(row("a"), 60, 114)
    pass(1_000)
    expect(shown).toBeNull()
  })
})
