// @vitest-environment jsdom
import { expect, it, vi } from "vitest"
import type { MessagesAccess, MessagesListTalksParams, NessaPage } from "@nessa/client"

import { openDesk } from "./app/desk"
import { showPage } from "./app/page"
import { isAbout } from "./app/words"

const settled = () => new Promise((done) => setTimeout(done))

const mia = { address: "+1 (604) 555-0142", name: "Mia" }

async function aPage(pick: (mac: { access: MessagesAccess }) => Promise<unknown>) {
  const mac: { access: MessagesAccess } = {
    access: { missing: "full_disk_access", program: "/Applications/Nessa.app" },
  }
  const asked: unknown[] = []
  const main = document.createElement("main")
  const desk = openDesk({
    refusal: () => "unavailable",
    client: {
      messages: {
        getAccess: async () => mac.access,
        listTalks: async ({ text }: MessagesListTalksParams = {}) => {
          const talks = [
            { talkId: "mia", name: "Mia Chen", group: false, people: [mia], unread: 1 },
            { talkId: "trip", name: "Lake trip", group: true, people: [mia], unread: 0 },
          ]
          if (text === "broken") throw new Error("messages_failed")
          if (text === "i") return { items: talks, complete: false }
          const items = text ? talks.filter((one) => isAbout(one, text)) : talks
          return { items, complete: text !== undefined }
        },
        list: async () => ({ items: [] }),
      },
    },
  })
  const nessa = {
    theme: "dark",
    client: {
      messages: {
        getPerson: async () => ({
          names: [],
          complete: true,
          picture: { kind: "png", data: "AAAA" },
        }),
      },
    },
    onTheme: () => () => {},
    pick: (ask: unknown) => {
      asked.push(ask)
      return pick(mac)
    },
  } as unknown as NessaPage
  showPage({ main, desk, nessa, clock: () => 0 })
  await desk.load()
  const press = async (text: string) => {
    const found = Array.from(main.querySelectorAll("button")).find((each) =>
      each.textContent?.startsWith(text),
    )
    found?.click()
    await settled()
  }
  return { main, asked, press }
}

it("[MESSAGES-017|test|asked-with-one-press] asks for the messages with one press, and shows the talks once allowed", async () => {
  const { main, asked, press } = await aPage(async (mac) => {
    mac.access = {}
    return { to: "messages" }
  })
  expect(main.textContent).toContain("Other programs on this Mac can ask Nessa for them")
  expect(asked).toEqual([])
  await press("Allow")
  expect(asked).toEqual([{ kind: "access", to: "messages" }])
  expect(main.querySelector("[data-talk=mia]")).not.toBeNull()
})

it("[MESSAGES-017|test|by-hand] keeps asking when it was closed, and gives the steps where Nessa can't ask", async () => {
  const closed = await aPage(async () => null)
  await closed.press("Allow")
  await closed.press("Allow")
  expect(closed.asked).toHaveLength(2)

  const away = await aPage(async () => {
    throw new Error("unavailable")
  })
  await away.press("Allow")
  expect(away.main.textContent).toContain("/Applications/Nessa.app")
  expect(away.main.textContent).toContain("Check again")
})

it("[MESSAGES-016|test|found-by-name-or-number] finds a conversation by its name or number, and shows the photo", async () => {
  const { main, press } = await aPage(async (mac) => {
    mac.access = {}
    return { to: "messages" }
  })
  await press("Allow")
  const search = main.querySelector<HTMLInputElement>("input[type=search]")
  const found = async (words: string) => {
    if (search) search.value = words
    search?.dispatchEvent(new Event("input"))
    await settled()
    return Array.from(main.querySelectorAll<HTMLElement>("[data-talk]")).map(
      (row) => row.dataset.talk,
    )
  }
  const older = "Search to find older ones"
  expect(search?.spellcheck).toBe(false)
  expect(search?.getAttribute("autocorrect")).toBe("off")
  expect(main.textContent).toContain(older)
  expect(await found("LAKE")).toEqual(["trip"])
  expect(main.textContent).not.toContain(older)
  expect(await found("0142")).toEqual(["mia", "trip"])
  expect(await found("604-555 01")).toEqual(["mia", "trip"])
  expect(await found("nobody")).toEqual([])
  expect(main.querySelector(".list")?.textContent).toBe("Nobody found.")
  const under = () => main.querySelector(".list > .quiet")?.textContent
  expect(await found("broken")).toEqual([])
  expect(under()).toBe("Older conversations can’t be searched now.")
  expect(await found("i")).toEqual(["mia", "trip"])
  expect(under()).toBe("Type more to find older ones.")
  void found("somebody")
  expect(under()).toBe("Searching…")
  expect(await found("")).toEqual(["mia", "trip"])
  expect(main.querySelector("[data-talk=mia] img")?.getAttribute("src")).toBe(
    "data:image/png;base64,AAAA",
  )
  expect(main.querySelector("[data-talk=mia]")?.textContent).toContain(
    "Mia Chen 1 unread",
  )
})

it("[MESSAGES-016|test|photos-a-few-at-a-time] stops watching the faces it takes away", async () => {
  const watched = new Set<Element>()
  vi.stubGlobal(
    "IntersectionObserver",
    class {
      observe = (face: Element) => void watched.add(face)
      unobserve = (face: Element) => void watched.delete(face)
    },
  )
  try {
    const { main, press } = await aPage(async (mac) => {
      mac.access = {}
      return { to: "messages" }
    })
    await press("Allow")
    const search = main.querySelector("input[type=search]")
    for (let again = 0; again < 3; again += 1) search?.dispatchEvent(new Event("input"))
    expect(watched.size).toBe(1)
    expect(Array.from(watched).every((face) => main.contains(face))).toBe(true)
  } finally {
    vi.unstubAllGlobals()
  }
})
