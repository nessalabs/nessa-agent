// @vitest-environment jsdom
import { expect, it } from "vitest"
import type { MessagesAccess, NessaPage } from "@nessa/client"

import { openDesk } from "./app/desk"
import { showPage } from "./app/page"

const settled = () => new Promise((done) => setTimeout(done))

async function aPage(pick: (mac: { access: MessagesAccess }) => Promise<unknown>) {
  const mac: { access: MessagesAccess } = {
    access: { missing: "full_disk_access", program: "/Nessa Messages.app" },
  }
  const asked: unknown[] = []
  const main = document.createElement("main")
  const desk = openDesk({
    refusal: () => "unavailable",
    client: {
      messages: {
        getAccess: async () => mac.access,
        findPeople: async () => ({ items: [], complete: true }),
        listTalks: async () => ({
          items: [{ talkId: "mia", name: "Mia", group: false, people: [], unread: 0 }],
          complete: true,
        }),
        list: async () => ({ items: [] }),
      },
    },
  })
  const nessa = {
    theme: "dark",
    onTheme: () => () => {},
    pick: (ask: unknown) => {
      asked.push(ask)
      return pick(mac)
    },
  } as unknown as NessaPage
  showPage({ main, desk, nessa })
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
  expect(main.textContent).toContain("Other programs on this Mac can ask it too")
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
  expect(away.main.textContent).toContain("/Nessa Messages.app")
  expect(away.main.textContent).toContain("Check again")
})
