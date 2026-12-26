import { describe, expect, it } from "vitest"
import { joinChats, listedAs, listedNow, type ChatPlace } from "./chat-place"
import { qualifyEntityId } from "./gateway-id"
import type { SessionSummary } from "./workspace-index"

const BOX = "box-1"
const boxes = new Map([[BOX, "gw-box"]])
const THERE = qualifyEntityId("gw-box", "c1")

const place = (work: ChatPlace["work"]): ChatPlace => ({
  sessionId: "c1",
  work,
  boxId: work === "here" ? null : BOX,
  trouble: null,
  told: null,
})

const chat = (id: string, over: Partial<SessionSummary> = {}): SessionSummary => ({
  id,
  channelId: "desktop",
  title: id,
  model: { provider: "openai", modelId: "gpt-5.6-terra" },
  status: "idle",
  startedAt: 1,
  updatedAt: 2,
  preview: "",
  pinned: false,
  unread: false,
  revision: 1,
  ...over,
})

const home = chat("c1", { title: "Named at home", pinned: true, revision: 4 })
const copy = chat(THERE, {
  channelId: "copy-folder",
  title: "Another name",
  preview: "Said on the box",
  startedAt: 9,
  updatedAt: 20,
  revision: 3,
})

describe("where a chat is listed", () => {
  it.each([
    ["here", "c1"],
    ["going", "c1"],
    ["there", THERE],
    ["returning", THERE],
  ] as const)("a chat that is %s is listed as %s", (work, id) => {
    expect(listedAs(place(work), boxes)).toBe(id)
  })

  it("a chat on a box this window does not reach stays under its own id", () => {
    expect(listedAs(place("there"), new Map())).toBe("c1")
  })
})

describe("one row for one chat", () => {
  it.each(["here", "going"] as const)("shows the chat at home while %s", (work) => {
    const { sessions, listed } = joinChats([home, copy], [place(work)], boxes, new Set())
    expect(sessions).toEqual([home])
    expect(listed).toEqual({ c1: "c1" })
  })

  it.each(["there", "returning"] as const)(
    "shows the box's work under the name kept at home while %s",
    (work) => {
      const { sessions, listed } = joinChats(
        [home, copy],
        [place(work)],
        boxes,
        new Set(),
      )
      expect(sessions).toEqual([
        {
          ...copy,
          gatewayId: "gw-box",
          channelId: "desktop",
          title: "Named at home",
          pinned: true,
          startedAt: 1,
          revision: 7,
        },
      ])
      expect(listed).toEqual({ c1: THERE })
    },
  )

  it("names a chat's row whichever gateway it was last listed on", () => {
    const old = qualifyEntityId("gw-before", "c1")
    expect(listedNow({ c1: THERE }, old)).toBe(THERE)
    expect(listedNow({ c1: "c1" }, old)).toBe("c1")
    expect(listedNow({}, old)).toBe(old)
  })

  it("keeps the row while the box has not answered yet", () => {
    const { sessions } = joinChats([home], [place("there")], boxes, new Set())
    expect(sessions).toMatchObject([{ id: THERE, title: "Named at home", revision: 4 }])
  })

  it("hides a copy whose place is not known, and leaves other chats alone", () => {
    const other = chat("c2")
    const { sessions } = joinChats([home, other, copy], [], boxes, new Set([THERE]))
    expect(sessions).toEqual([home, other])
  })
})
