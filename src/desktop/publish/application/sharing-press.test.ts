import { describe, expect, it } from "vitest"
import { heldSource } from "../../cloud/application/held-source"
import { CloudRefused } from "../../cloud/model/refusal"
import type { PageChange } from "../model/page-change"
import type { PublishedPage } from "../model/page"
import type { PagePerson } from "../model/people"
import { pageAwaits, type ShareRead } from "../model/share"
import { sharingPress, type UnseenEnd } from "./sharing-press"

const pageNow: PublishedPage = {
  pageId: "page",
  name: "Trip planner",
  url: "https://trip.nessa.page",
  kind: "app",
  access: "public",
  state: "live",
  copies: false,
  together: { on: false, anyone: "view", change: 1 },
  serversCanRead: false,
  artifact: null,
  version: 1,
  draft: null,
  change: 1,
} as unknown as PublishedPage

const person = (personId: string, role: PagePerson["role"] = "view") =>
  ({ personId, name: personId, role, change: 1 }) as unknown as PagePerson

type Action =
  | "done"
  | "lost"
  | "lost-but-done"
  | "refused"
  | "close-question"
  | "close-box"
  | "look"
  | "retry"
  | "page-gone"
  | "content-shared"
  | "offline"
  | "online"

const actions: readonly Action[] = [
  "done",
  "lost",
  "lost-but-done",
  "refused",
  "close-question",
  "close-box",
  "look",
  "retry",
  "page-gone",
  "content-shared",
  "offline",
  "online",
]

async function settle() {
  for (let turn = 0; turn < 12; turn += 1) await Promise.resolve()
}

function world() {
  let page: PublishedPage | null = pageNow
  let people = [person("you", "owner"), person("maya"), person("tom")]
  let followers = 0
  let offline = false
  const sent: PageChange["kind"][] = []
  const told: UnseenEnd[] = []
  let answer: { give: () => void; refuse: (error: unknown) => void } | undefined
  const perform = () => {
    const kind = sent.at(-1)
    if (kind === "make_private" && page) page = { ...page, access: "private" }
    if (kind === "remove_person") people = people.filter(({ role }) => role === "owner")
  }
  let ids = 0
  const held = heldSource<ShareRead, PageChange>({
    newId: () => String((ids += 1)),
    follow: () => {
      followers += 1
      return () => void (followers -= 1)
    },
    read: async () => {
      if (offline) throw new CloudRefused({ kind: "offline" })
      return page
        ? { standing: { kind: "page", page }, people, clash: null }
        : ({
            standing: { kind: "not_published", offer: { name: "Trip planner" } },
            people: null,
            clash: null,
          } as unknown as ShareRead)
    },
    change: (_, change) =>
      new Promise((give, refuse) => {
        sent.push(change.kind)
        answer = { give, refuse }
      }),
  })
  const press = sharingPress(held)
  press.tellUnseen((end) => told.push(end))
  const box = { open: true, question: true }
  const letGo = held.open()
  const unwatch = press.watch(() => true)
  const unask = press.question()
  const isSending = () => held.view().change.kind === "sending"
  const reply = (run: (to: NonNullable<typeof answer>) => void) => {
    if (!answer || !isSending()) return false
    const to = answer
    answer = undefined
    run(to)
    return true
  }
  const closeQuestion = () => {
    if (!box.question) return false
    box.question = false
    const { kind } = held.view().change
    if (kind === "unsure" || kind === "refused") held.dismiss()
    unask()
    return true
  }
  const act = (action: Action): boolean => {
    const { change } = held.view()
    switch (action) {
      case "done":
        return reply(({ give }) => {
          perform()
          give()
        })
      case "lost":
      case "lost-but-done":
        return reply(({ refuse }) => {
          if (action === "lost-but-done") perform()
          refuse(new CloudRefused({ kind: "unanswered" }))
        })
      case "refused":
        return reply(({ refuse }) => refuse(new CloudRefused({ kind: "not_allowed" })))
      case "close-question":
        return closeQuestion()
      case "close-box":
        if (!box.open) return false
        box.open = false
        unwatch()
        letGo()
        if (box.question) unask()
        box.question = false
        return true
      case "look":
        if (!box.open || change.kind !== "unsure") return false
        held.dismiss()
        return true
      case "retry":
        return box.question && change.kind === "unsure" && held.retry()
      case "page-gone":
        if (!page) return false
        page = null
        return true
      case "content-shared":
        if (!page || page.accessFixed) return false
        page = { ...page, accessFixed: "shared_content" }
        return true
      case "offline":
        if (offline) return false
        offline = true
        return true
      case "online":
        if (!offline) return false
        offline = false
        held.reread()
        return true
    }
  }
  return {
    held,
    press,
    box,
    seesItWentThrough: () => {
      const { change, read } = held.view()
      if (!box.open || change.kind !== "unsure" || read.kind !== "read") return false
      if (pageAwaits(read.value, change.change)) return false
      held.dismiss()
      return true
    },
    sent,
    told,
    act,
    page: () => page,
    followers: () => followers,
    leaveQuestion: unask,
    removedElsewhere: () => {
      people = people.filter(({ personId }) => personId !== "maya")
    },
    publishAgain: () => {
      page = { ...pageNow, pageId: "another" }
    },
  }
}

async function played(path: readonly Action[]) {
  const now = world()
  await settle()
  expect(now.press.goPrivate(["maya", "tom"])).toBe(true)
  let ended = false
  for (const action of path) {
    const before = now.sent.length
    const wasUnsure = now.held.view().change.kind === "unsure"
    const applied = now.act(action)
    if (!applied) return undefined
    await settle()
    if (now.seesItWentThrough()) await settle()
    const { change } = now.held.view()
    const isPutAside =
      wasUnsure && ["look", "close-question", "close-box"].includes(action)
    if (ended || isPutAside) expect(now.sent.length, path.join(" > ")).toBe(before)
    if (isPutAside || change.kind === "refused") ended = true
    if (["lost", "lost-but-done", "refused"].includes(action) && !now.box.question)
      ended = true
    if (ended) expect(now.press.going(), path.join(" > ")).toBeNull()
  }
  return now
}

describe("a sharing press whose screens may close", () => {
  it("[PAGEUI-003|test|press-in-every-order] goes on to private or stops for good, in every order of answers and closings", async () => {
    let paths: readonly (readonly Action[])[] = [[]]
    let runs = 0
    let private_ = 0
    for (let depth = 0; depth < 6; depth += 1) {
      const next: (readonly Action[])[] = []
      for (const path of paths)
        for (const action of actions) {
          const tried = [...path, action]
          const now = await played(tried)
          if (!now) continue
          runs += 1
          const { change } = now.held.view()
          const label = tried.join(" > ")
          const isQuiet = change.kind === "none"
          if (isQuiet) expect(now.press.going(), label).toBeNull()
          if (isQuiet && !now.box.open) expect(now.followers(), label).toBe(0)
          if (now.page()?.access === "private") private_ += 1
          if (change.kind === "sending" || now.box.open) next.push(tried)
          const isResting = change.kind !== "sending" && !now.box.open
          if (isResting) {
            expect(now.press.going(), label).toBeNull()
            expect(now.followers(), label).toBe(0)
          }
          const onlyAnswered = tried.every((each) =>
            ["done", "close-question", "close-box"].includes(each),
          )
          if (onlyAnswered && isQuiet) expect(now.page()?.access, label).toBe("private")
          const isHalfway = isQuiet && !now.box.open && now.page()?.access === "public"
          if (isHalfway && tried[0] === "close-box")
            expect(now.told.length, label).toBe(1)
        }
      paths = next
    }
    expect(runs).toBeGreaterThan(300)
    expect(private_).toBeGreaterThan(10)
  }, 30_000)

  it("[PAGEUI-003|test|press-is-for-its-page] never makes a page published later private", async () => {
    const now = world()
    await settle()
    now.press.goPrivate(["maya", "tom"])
    now.act("close-question")
    now.act("page-gone")
    now.act("done")
    await settle()
    expect(now.press.going()).toBeNull()
    now.publishAgain()
    now.held.reread()
    await settle()
    expect(now.sent).toEqual(["remove_person"])
  })

  it("[PAGEUI-003|test|press-is-for-its-page] leaves another page alone that took the place of the first", async () => {
    const now = world()
    await settle()
    now.press.goPrivate(["maya", "tom"])
    now.publishAgain()
    now.act("done")
    await settle()
    expect(now.press.going()).toBeNull()
    expect(now.sent).toEqual(["remove_person"])
  })

  it("[PAGEUI-003|test|closed-on-the-way] does not go on once its question left after a lost answer, though another screen sees it went through", async () => {
    const now = world()
    await settle()
    now.press.goPrivate(["maya", "tom"])
    now.act("lost")
    await settle()
    now.leaveQuestion()
    now.removedElsewhere()
    now.held.reread()
    await settle()
    expect(now.seesItWentThrough()).toBe(true)
    await settle()
    expect(now.sent).toEqual(["remove_person"])
  })

  it.each([true, false])(
    "[PAGEUI-005|test|told-after-closing] tells that it stopped when the page can't be read after a step, closed first: %s",
    async (closedFirst) => {
      const now = world()
      await settle()
      now.press.goPrivate(["maya", "tom"])
      if (closedFirst) now.act("close-box")
      now.act("offline")
      now.act("done")
      await settle()
      if (!closedFirst) {
        expect(now.told).toEqual([])
        now.act("close-box")
        await settle()
      }
      expect(now.sent).toEqual(["remove_person"])
      expect(now.told).toMatchObject([
        { kind: "make_private", refusal: { kind: "offline" }, isLost: false },
      ])
      expect(now.press.going()).toBeNull()
      expect(now.followers()).toBe(0)
    },
  )

  it("[PAGEUI-003|test|closed-on-the-way] goes on when only an earlier read had failed", async () => {
    const now = world()
    await settle()
    now.act("offline")
    now.held.reread()
    await settle()
    now.press.goPrivate(["maya", "tom"])
    now.act("close-box")
    now.act("online")
    now.act("offline")
    now.act("done")
    now.act("online")
    await settle()
    now.act("done")
    await settle()
    expect(now.page()?.access).toBe("private")
    expect(now.told).toEqual([])
  })

  it("[PAGEUI-005|test|told-after-closing] tells that it stopped halfway when the page can no longer go private", async () => {
    const now = world()
    await settle()
    now.press.goPrivate(["maya", "tom"])
    now.act("close-box")
    now.act("content-shared")
    now.act("done")
    await settle()
    expect(now.sent).toEqual(["remove_person"])
    expect(now.told).toMatchObject([
      { name: "Trip planner", kind: "make_private", isLost: false },
    ])
  })
})
