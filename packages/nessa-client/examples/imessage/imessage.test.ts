import { describe, expect, it, vi } from "vitest"
import type {
  MessageEntry,
  MessagesAccess,
  MessagesListParams,
  MessagesListTalksParams,
} from "@nessa/client"

import { openDesk } from "./app/desk"
import { openFaces } from "./app/faces"
import { linesOf } from "./app/thread"
import {
  briefly,
  emojiOf,
  glimpse,
  initials,
  missingWords,
  reactionIn,
  saidIn,
  unreadWords,
  when,
} from "./app/words"

const said = (messageId: string, rest: Partial<MessageEntry> = {}): MessageEntry => ({
  messageId,
  talkId: "mia",
  talkName: "Mia",
  fromMe: false,
  at: { unixMs: 1, here: "Wed 2026-12-30 09:15" },
  text: messageId,
  unread: false,
  files: [],
  ...rest,
})

class Refused extends Error {
  constructor(readonly code: string) {
    super(code)
  }
}

function aMac() {
  const mac = {
    access: {} as MessagesAccess,
    refuses: undefined as string | undefined,
    asked: [] as MessagesListParams[],
    waits: undefined as Promise<void> | undefined,
    listsLate: undefined as Promise<void> | undefined,
    arrived: [] as MessageEntry[],
    quiet: false,
    searched: [] as string[],
    searchesLate: undefined as Promise<void> | undefined,
    next: "page-2",
  }
  const answer = async <Told>(told: () => Told) => {
    await mac.waits
    if (mac.refuses) throw new Refused(mac.refuses)
    return told()
  }
  const talk = (talkId: string) => ({
    talkId,
    name: talkId,
    group: false,
    people: [],
    unread: 0,
  })
  const desk = openDesk({
    refusal: (cause) => (cause as Refused).code,
    client: {
      messages: {
        getAccess: () => answer(() => mac.access),
        listTalks: async ({ text }: MessagesListTalksParams = {}) => {
          if (text === undefined)
            return answer(() => ({ items: [talk("mia"), talk("sam")], complete: false }))
          mac.searched.push(text)
          await mac.searchesLate
          const all = [talk("mia"), talk("sam"), talk("samira")]
          return answer(() => ({
            items: all.filter(({ name }) => name.includes(text)),
            complete: true,
          }))
        },
        list: async (asked = {}) => {
          mac.asked.push(asked)
          const late = mac.listsLate
          const told = await answer(() =>
            asked.before
              ? { items: [said("old")] }
              : {
                  items: [
                    ...(mac.quiet ? [] : [said(`new from ${asked.with}`)]),
                    ...mac.arrived,
                  ],
                  next: mac.next,
                },
          )
          await late
          return told
        },
      },
    },
  })
  return { mac, desk }
}

const texts = (desk: ReturnType<typeof aMac>["desk"]) => {
  const reading = desk.state().open?.reading
  return reading?.kind === "read" ? reading.entries.map(({ text }) => text) : reading
}

describe("the iMessage page", () => {
  it("[MESSAGES-016|test|asks-for-what-is-missing] says what is missing, and shows the talks once it is there", async () => {
    const { mac, desk } = aMac()
    mac.access = { missing: "full_disk_access", program: "/Applications/Nessa.app" }
    await desk.load()
    expect(desk.state().shown).toEqual({ kind: "missing", access: mac.access })
    expect(missingWords(mac.access)).toMatchObject({ program: "/Applications/Nessa.app" })
    expect(desk.showsNothing()).toBe(true)
    const asItWas = desk.state()
    await desk.load()
    expect(desk.state()).toBe(asItWas)
    mac.access = {}
    await desk.load()
    expect(desk.state().shown).toMatchObject({ kind: "talks" })
    expect(desk.showsNothing()).toBe(false)
  })

  it("[MESSAGES-016|test|refused-or-failed] says why nothing is shown, and keeps nothing it read", async () => {
    const { mac, desk } = aMac()
    await desk.load()
    await desk.open("mia")
    mac.refuses = "not_allowed"
    await desk.load()
    expect(desk.state()).toEqual({ shown: { kind: "failed", code: "not_allowed" } })
    expect(desk.showsNothing()).toBe(true)
    mac.refuses = "messages_failed"
    await desk.load()
    expect(desk.showsNothing()).toBe(true)
    mac.refuses = undefined
    await desk.load()
    expect(desk.showsNothing()).toBe(false)
  })

  it("[MESSAGES-016|test|found-however-old] shows what it has at once, then every talk, and answers only the newest words", async () => {
    const { mac, desk } = aMac()
    const found = () => {
      const { found } = desk.state()
      return [found?.kind, ...(found?.talks.map(({ talkId }) => talkId) ?? [])]
    }
    const settled = () => new Promise((done) => setTimeout(done))
    await desk.load()
    let answerNow = () => {}
    mac.searchesLate = new Promise((done) => {
      answerNow = done
    })
    desk.search("s")
    desk.search(" sam ")
    desk.search("sam")
    expect(found()).toEqual(["looking", "sam"])
    answerNow()
    await settled()
    expect(mac.searched).toEqual(["s", "sam"])
    expect(found()).toEqual(["found", "sam", "samira"])
    desk.search("sami")
    expect(found()).toEqual(["looking", "samira"])
    await settled()
    await desk.open("samira")
    desk.search("")
    expect(desk.state().found).toBeUndefined()
    expect(desk.state().open?.talk?.name).toBe("samira")

    desk.search("sam")
    await settled()
    mac.refuses = "messages_failed"
    desk.search("mia")
    await settled()
    expect(found()).toEqual(["failed", "mia"])
    await desk.load()
    expect(desk.state().found).toBeUndefined()
    mac.refuses = undefined
    await desk.load()
    await settled()
    expect(found()).toEqual(["found", "mia"])
  })

  it.each(["not_allowed", "messages_not_ready"])(
    "[MESSAGES-016|test|refused-or-failed] keeps nothing it read when a search is the first to hear %s",
    async (refused) => {
      const { mac, desk } = aMac()
      await desk.load()
      await desk.open("mia")
      mac.refuses = refused
      desk.search("sam")
      await new Promise((done) => setTimeout(done))
      expect(desk.state()).toEqual({ shown: { kind: "failed", code: refused } })
      expect(desk.showsNothing()).toBe(true)
    },
  )

  it("[MESSAGES-016|test|found-however-old] asks again after a look that came while it was asking", async () => {
    const { mac, desk } = aMac()
    const settled = () => new Promise((done) => setTimeout(done))
    await desk.load()
    let fail = () => {}
    mac.searchesLate = new Promise((_, no) => {
      fail = () => no(new Error("late"))
    })
    desk.search("sam")
    mac.access = { missing: "full_disk_access" }
    await desk.load()
    mac.access = {}
    await desk.load()
    const late = fail
    mac.searchesLate = undefined
    late()
    await settled()
    expect(mac.searched).toEqual(["sam", "sam"])
    expect(desk.state().found).toMatchObject({ kind: "found", words: "sam" })
  })

  it("[MESSAGES-016|test|earlier-messages] puts earlier messages before the ones shown", async () => {
    const { mac, desk } = aMac()
    await desk.load()
    await desk.open("mia")
    expect(texts(desk)).toEqual(["new from mia"])
    mac.refuses = "messages_failed"
    await desk.earlier()
    expect(desk.state().open?.reading).toMatchObject({ more: "failed" })
    mac.refuses = undefined
    await desk.earlier()
    expect(texts(desk)).toEqual(["old", "new from mia"])
    await desk.earlier()
    expect(mac.asked).toHaveLength(3)
  })

  it("[MESSAGES-016|test|a-talk-is-read] shows what arrived in the open talk when the person comes back", async () => {
    const { mac, desk } = aMac()
    await desk.load()
    await desk.open("mia")
    await desk.earlier()
    mac.arrived = [said("just now")]
    await desk.load()
    expect(texts(desk)).toEqual(["old", "new from mia", "just now"])
    mac.arrived = []
    await desk.load()
    expect(texts(desk)).toEqual(["old", "new from mia"])
    mac.arrived = [said("much later")]
    mac.quiet = true
    await desk.load()
    expect(texts(desk)).toEqual(["much later"])
  })

  it("[MESSAGES-016|test|a-talk-is-read] keeps the newest look when an older one answers after it", async () => {
    const { mac, desk } = aMac()
    await desk.load()
    await desk.open("mia")
    let release = () => {}
    mac.listsLate = new Promise((resolve) => (release = resolve))
    mac.arrived = [said("first")]
    const older = desk.load()
    await vi.waitFor(() => expect(mac.asked).toHaveLength(2))
    mac.listsLate = undefined
    await Promise.resolve()
    mac.arrived = [said("first"), said("second")]
    await desk.load()
    release()
    await older
    expect(texts(desk)).toEqual(["new from mia", "first", "second"])
  })

  it("[MESSAGES-016|test|earlier-messages] keeps what arrived while earlier messages were on their way", async () => {
    for (const [quiet, shown] of [
      [false, ["old", "new from mia", "just now"]],
      [true, ["just now"]],
    ] as const) {
      const { mac, desk } = aMac()
      await desk.load()
      await desk.open("mia")
      let release = () => {}
      mac.waits = new Promise((resolve) => (release = resolve))
      const slow = desk.earlier()
      mac.waits = undefined
      mac.arrived = [said("just now")]
      mac.quiet = quiet
      mac.next = "page-3"
      await desk.load()
      release()
      await slow
      expect(texts(desk)).toEqual(shown)
      expect(desk.state().open?.reading).not.toHaveProperty("more")
    }
  })

  it("[MESSAGES-016|test|the-last-one-pressed] shows the talk pressed last, whichever answers first", async () => {
    const { mac, desk } = aMac()
    await desk.load()
    let release = () => {}
    mac.waits = new Promise((resolve) => (release = resolve))
    const slow = desk.open("mia")
    mac.waits = undefined
    await desk.open("sam")
    release()
    await slow
    expect(texts(desk)).toEqual(["new from sam"])
    desk.leave()
    expect(desk.state().open).toBeUndefined()
  })

  it("tells times, reactions and files in words", () => {
    const latest = new Date(2026, 11, 31, 8)
    expect(when("Thu 2026-12-31 07:15", latest)).toBe("Today 07:15")
    expect(when("Wed 2026-12-30 09:15", latest)).toBe("Yesterday 09:15")
    expect(when("Wed 2025-12-31 09:15", latest)).toBe("Dec 31, 2025 09:15")
    expect(when("no time", latest)).toBe("no time")
    expect(reactionIn(said("", { reaction: { kind: "loved", to: "1" } }))).toBe(
      "Loved a message",
    )
    expect(
      reactionIn(said("", { reaction: { kind: "other", emoji: "🎉", to: "1" } })),
    ).toBe("Reacted 🎉")
    expect(briefly("Thu 2026-12-31 07:15", latest)).toBe("07:15")
    expect(briefly("Fri 2026-12-25 09:15", latest)).toBe("Friday")
    expect(briefly("Thu 2026-12-24 09:15", latest)).toBe("Dec 24")
    expect(briefly("Wed 2025-12-31 09:15", latest)).toBe("Dec 31, 2025")
    expect(saidIn(said(""))).toBeUndefined()
    expect(saidIn(said("Look", { files: [{ name: "lake.heic" }] }))).toBe(
      "Look\nlake.heic",
    )
    expect(
      unreadWords({
        talkId: "a",
        name: "a",
        group: false,
        people: [],
        unread: 2,
      }),
    ).toBe("2 unread")
    expect(["Mia Chen", "E\u0301lodie", "किरण", "+1 604 555 0142"].map(initials)).toEqual(
      ["MC", "E\u0301", "कि", undefined],
    )
    const mia = { talkId: "a", name: "a", group: false, people: [], unread: 0 }
    expect(glimpse(mia)).toBeUndefined()
    expect(glimpse({ ...mia, newest: said("See you") })).toBe("See you")
    expect(emojiOf(said("", { reaction: { kind: "liked", to: "1" } }))).toBe("👍")
  })

  it("[MESSAGES-016|test|laid-out-like-messages] puts a reaction on its message, and the time where a pause was", () => {
    const at = (unixMs: number) => ({ at: { unixMs, here: "" } })
    const hour = 60 * 60 * 1000
    const sam = { address: "+16045550117" }
    const loved = { reaction: { kind: "loved", to: "1" } as const, fromMe: true }
    const lines = linesOf([
      said("1", { ...at(hour), from: sam }),
      said("2", { ...at(hour + 1), from: sam }),
      said("3", { ...at(hour + 2), ...loved }),
      said("4", { ...at(hour + 3), ...loved, reaction: { kind: "liked", to: "1" } }),
      said("5", { ...at(hour + 4), reaction: { kind: "liked", to: "gone" }, from: sam }),
      said("6", { ...at(3 * hour), from: sam }),
    ])
    expect(
      lines.map(({ entry, reactions, afterPause, starts, ends }) => [
        entry.messageId,
        reactions.map(({ messageId }) => messageId),
        afterPause,
        starts,
        ends,
      ]),
    ).toEqual([
      ["1", ["4"], true, true, false],
      ["2", [], false, false, false],
      ["5", [], false, false, true],
      ["6", [], true, true, true],
    ])
  })

  it("[MESSAGES-016|test|photos-a-few-at-a-time] asks for each photo once, three at a time", async () => {
    const waiting: (() => void)[] = []
    const asked: string[] = []
    const arrived: string[] = []
    const faces = openFaces(
      async ({ address }) => {
        asked.push(address)
        await new Promise<void>((done) => waiting.push(done))
        if (address === "b") throw new Error("busy")
        return { names: [], complete: true, picture: { kind: "png", data: address } }
      },
      (address) => arrived.push(address),
    )
    for (const address of ["a", "b", "c", "d", "a"]) faces.ask(address)
    expect(asked).toEqual(["a", "b", "c"])
    waiting.splice(0).forEach((done) => done())
    await vi.waitFor(() => expect(asked).toEqual(["a", "b", "c", "d"]))
    expect(faces.of("a")).toBe("data:image/png;base64,a")
    expect(faces.of("b")).toBeUndefined()
    faces.ask("b")
    expect(asked).toHaveLength(4)
    faces.again()
    faces.ask("b")
    expect(asked.slice(4)).toEqual(["b"])
    faces.forget()
    waiting.splice(0).forEach((done) => done())
    await new Promise((done) => setTimeout(done))
    expect(arrived).toEqual(["a", "c"])
  })
})
