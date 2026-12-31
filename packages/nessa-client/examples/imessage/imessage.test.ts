import { describe, expect, it, vi } from "vitest"
import type { MessageEntry, MessagesAccess, MessagesListParams } from "@nessa/client"

import { openDesk } from "./app/desk"
import { briefly, missingWords, reactionIn, saidIn, unreadWords, when } from "./app/words"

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
        findPeople: () => answer(() => ({ items: [], complete: true })),
        listTalks: () =>
          answer(() => ({ items: [talk("mia"), talk("sam")], complete: true })),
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
    mac.access = { missing: "full_disk_access", program: "/Nessa Messages.app" }
    await desk.load()
    expect(desk.state().shown).toEqual({ kind: "missing", access: mac.access })
    expect(missingWords(mac.access)).toMatchObject({ program: "/Nessa Messages.app" })
    mac.access = {}
    await desk.load()
    expect(desk.state().shown).toMatchObject({ kind: "talks" })
  })

  it("[MESSAGES-016|test|refused-or-failed] says why nothing is shown, and keeps nothing it read", async () => {
    const { mac, desk } = aMac()
    await desk.load()
    await desk.open("mia")
    mac.refuses = "not_allowed"
    await desk.load()
    expect(desk.state()).toEqual({ shown: { kind: "failed", code: "not_allowed" } })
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
    const latest = "Thu 2026-12-31 08:00"
    expect(when("Wed 2026-12-30 09:15", latest)).toBe("Dec 30, 09:15")
    expect(when("Wed 2025-12-31 09:15", latest)).toBe("Dec 31, 2025, 09:15")
    expect(reactionIn(said("", { reaction: { kind: "loved", to: "1" } }))).toBe(
      "Loved a message",
    )
    expect(
      reactionIn(said("", { reaction: { kind: "other", emoji: "🎉", to: "1" } })),
    ).toBe("Reacted 🎉")
    expect(briefly("Wed 2026-12-30 09:15", latest)).toBe("Dec 30, 09:15")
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
  })
})
