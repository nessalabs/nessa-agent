import { expect, it } from "vitest"
import {
  checkReachable,
  type CheckReachableResult,
  type Invariant,
} from "../../model/check-reachable"
import {
  fileSays,
  isAsking,
  listedNow,
  newPage,
  ownRequest,
  requestsPage,
  sheetOf,
  type Did,
  type Page,
  type Question,
  type Told,
} from "./page"
import { sameText, type Listed, type RequestText } from "./request"

type Files = Readonly<Record<string, number>>
type Rule = typeof requestsPage

const written = (id: string, version: number): RequestText => ({
  method: "GET",
  address: `${id}${version}`,
  headers: "",
  body: "",
})
const typedOver = (text: RequestText): RequestText => ({ ...text, body: "typed" })
const listed = (id: string, version: number): Listed => ({
  id,
  method: "GET",
  address: `${id}${version}`,
  mark: `${version}`,
})
const found = (files: Files): Told => ({
  told: "found",
  found: {
    requests: Object.entries(files).map(([id, version]) => listed(id, version)),
    hasMore: false,
    ports: [5173],
  },
})
const answerTo = (id: string, text: RequestText): Told => ({
  told: "answered",
  answer: {
    status: 200,
    headers: [{ name: id, value: JSON.stringify(text) }],
    body: new Uint8Array(),
    size: 0,
    isCut: false,
    milliseconds: 1,
    leftOut: [],
  },
})
const lost: Told = {
  told: "not_answered",
  refused: { why: "nothing_there", mayHaveArrived: false },
}

type Step =
  | { readonly do: Did }
  | { readonly files: Files }
  | { readonly to: Question; readonly told: Told }

interface World {
  readonly page: Page
  readonly files: Files
  readonly late: readonly Question[]
  readonly broke: readonly string[]
}

const answers = (question: Question, files: Files, page: Page): readonly Told[] => {
  switch (question.about) {
    case "find":
      return page.found
        ? [found(files)]
        : [found(files), { told: "not_found", why: "unanswered" }]
    case "text": {
      const version = files[question.id]
      if (version === undefined) return [{ told: "unread", why: "gone" }]
      const text = written(question.id, version)
      return [
        { told: "text", text, mark: `${version}` },
        { told: "unread", why: "busy" },
      ]
    }
    case "send":
      return [
        sameText(question.text, written("a", 1))
          ? lost
          : answerTo(question.id, question.text),
      ]
  }
}

const steps =
  (start: Files, changed: Files) =>
  ({ page, files, late }: World): readonly Step[] => {
    const text = sheetOf(page)?.text
    const { open } = page
    const sends = (sent: RequestText, id: string): Step => ({
      do: { did: "send", id, text: sent },
    })
    return [
      ...(files === start && changed !== start ? [{ files: changed }] : []),
      ...(files === changed && Object.keys(changed).length === 0
        ? [{ files: start }]
        : []),
      ...(changed === start
        ? []
        : [{ do: { did: "look" } } as const, { do: { did: "read_again" } } as const]),
      { do: { did: "pick", id: "a" } },
      { do: { did: "pick", id: "b" } },
      ...(text && open === "a"
        ? [
            { do: { did: "type", text: typedOver(text) } } as const,
            sends(written("a", 1), "a"),
          ]
        : []),
      ...(text && open && (open === "a" || changed === start) ? [sends(text, open)] : []),
      ...[...page.asking, ...late].flatMap((to) =>
        answers(to, files, page).map((told): Step => ({ to, told })),
      ),
    ]
  }

const isTyped = (text: RequestText | undefined) => text?.body === "typed"

const broken = (before: Page, step: Step, after: Page): readonly string[] => {
  const names: string[] = []
  const was = sheetOf(before)
  const reread = "to" in step && step.to.about === "text" ? step.to.id : undefined
  if ("to" in step && before.open !== undefined) {
    const now = sheetOf(after, before.open)
    const same =
      now?.text && was?.text ? sameText(now.text, was.text) : now?.text === was?.text
    if (after.open !== before.open || (reread !== before.open && !same))
      names.push("open-changes-only-when-asked")
  }
  for (const [id, sheet] of Object.entries(before.sheets)) {
    const typesHere = "do" in step && step.do.did === "type" && id === before.open
    if (!isTyped(sheet.text) || typesHere || reread === id) continue
    if (!isTyped(sheetOf(after, id)?.text)) names.push("typed-is-not-lost")
  }
  if (
    "do" in step &&
    step.do.did === "type" &&
    !after.asking.every((one) => one.about !== "text" || one.id !== after.open)
  )
    names.push("typed-is-not-lost")
  if ("do" in step && step.do.did === "send") {
    const sent = after.asking.find(({ ask }) => ask > before.asks)
    const shown = was?.text
    if (
      sent &&
      !(
        sent.about === "send" &&
        sent.id === before.open &&
        shown &&
        sameText(sent.text, shown)
      )
    )
      names.push("sends-what-was-shown")
  }
  return names
}

const played =
  (rule: Rule) =>
  ({ page, files, late }: World, step: Step): World => {
    if ("files" in step) return { page, files: step.files, late, broke: [] }
    const next =
      "do" in step ? rule(page, step.do) : rule(page, { ...step.told, ask: step.to.ask })
    const dropped = page.asking.filter(
      (one) =>
        !next.asking.some(({ ask }) => ask === one.ask) &&
        !("to" in step && step.to === one),
    )
    return {
      page: next,
      files,
      late: [
        ...late.filter((one) => !("to" in step && step.to === one)),
        ...dropped,
      ].slice(-1),
      broke: broken(page, step, next),
    }
  }

const plain = (question: Question) => ({ ...question, ask: 0 })
const keyOf = ({ page, files, late, broke }: World) =>
  JSON.stringify([
    page.asking.map((one) => JSON.stringify(plain(one))).sort(),
    page.found,
    page.notFound,
    page.open,
    Object.entries(page.sheets).sort(([a], [b]) => a.localeCompare(b)),
    files,
    late.map(plain),
    broke,
  ])

const invariants: readonly Invariant<World, Step>[] = [
  ...["open-changes-only-when-asked", "typed-is-not-lost", "sends-what-was-shown"].map(
    (name) => ({ name, check: ({ broke }: World) => !broke.includes(name) }),
  ),
  {
    name: "answer-stands-with-its-request",
    check: ({ page }) =>
      Object.entries(page.sheets).every(([id, { outcome }]) => {
        if (outcome === undefined || !("answer" in outcome)) return true
        const [of] = outcome.answer.headers
        return of?.name === id && of.value === JSON.stringify(outcome.sent)
      }),
  },
  {
    name: "one-at-a-time",
    check: ({ page }) =>
      new Set(page.asking.map((one) => (one.about === "find" ? "" : one.about + one.id)))
        .size === page.asking.length,
  },
  {
    name: "mark-is-of-the-text",
    check: ({ page }) =>
      Object.entries(page.sheets).every(
        ([
          id,
          {
            read,
            listed: { mark },
          },
        ]) => read === undefined || read.address === `${id}${mark}`,
      ),
  },
  {
    name: "open-is-listed",
    check: ({ page }) =>
      page.open === undefined || listedNow(page).some(({ id }) => id === page.open),
  },
  {
    name: "can-go-on",
    check: ({ page }) => {
      if (page.asking.length > 0) return true
      if (page.found === undefined) return page.notFound !== undefined
      const sheet = sheetOf(page)
      return sheet?.text !== undefined || sheet?.unread !== undefined
    },
  },
  {
    name: "unread-is-of-now",
    check: ({ page }) =>
      page.asking.length > 0 ||
      Object.entries(page.sheets).every(
        ([id, { text, unread }]) =>
          unread === undefined ||
          (text === undefined
            ? id !== page.open ||
              fileSays(page, id) === "gone" ||
              (fileSays(page, id) === "same" && unread !== "gone")
            : fileSays(page, id) !== "same"),
      ),
  },
]

const start: Files = { a: 1, b: 1 }
const changes: readonly Files[] = [start, { a: 2 }, { b: 1, a: 1 }, {}]

const explore = (rule: Rule, changed: Files): CheckReachableResult<World, Step> =>
  checkReachable<World, Step>({
    initial: { page: newPage, files: start, late: [], broke: [] },
    actions: steps(start, changed),
    step: played(rule),
    key: keyOf,
    invariants,
    maxStates: 400_000,
  })

it.each(changes)(
  "[APITEST-006|test|every-order] keeps answers, typing and what is open when the files become %j",
  (changed) => {
    const seen = explore(requestsPage, changed)
    expect(seen.violation).toBeUndefined()
    expect(seen.truncated).toBe(false)
    expect(seen.visited).toBeGreaterThan(changed === start ? 100 : 1_000)
  },
  60_000,
)

it("[APITEST-006|test|controls-that-break-it] is caught when a part of it is taken away", () => {
  const isTold = (event: Parameters<Rule>[1], ...told: readonly string[]) =>
    "told" in event && told.includes(event.told)
  const broken: Readonly<Record<string, Rule>> = {
    "open-changes-only-when-asked": (page, event) => {
      const next = requestsPage(page, event)
      const first = next.found?.requests[0]
      return isTold(event, "found") && first ? { ...next, open: first.id } : next
    },
    "typed-is-not-lost": (page, event) => {
      const next = requestsPage(page, event)
      return "did" in event && event.did === "pick" && next.open !== page.open
        ? {
            ...next,
            sheets: Object.fromEntries(
              Object.entries(next.sheets).filter(([id]) => id !== page.open),
            ),
          }
        : next
    },
    "sends-what-was-shown": (page, event) => {
      const text = sheetOf(page)?.text
      return requestsPage(
        page.open && text && "did" in event && event.did === "send"
          ? {
              ...page,
              sheets: { [page.open]: { listed: listed("a", 1), text: event.text } },
            }
          : page,
        event,
      )
    },
    "answer-stands-with-its-request": (page, event) =>
      requestsPage(
        page,
        isTold(event, "answered") && "ask" in event
          ? {
              ...event,
              ask: page.asking.filter(({ about }) => about === "send").at(-1)?.ask ?? 0,
            }
          : event,
      ),
    "one-at-a-time": (page, event) => {
      if (!("did" in event && event.did === "send")) return requestsPage(page, event)
      const next = requestsPage({ ...page, asking: [] }, event)
      return { ...next, asking: [...page.asking, ...next.asking] }
    },
    "mark-is-of-the-text": (page, event) =>
      requestsPage(
        page,
        "told" in event && event.told === "text" ? { ...event, mark: "9" } : event,
      ),
    "open-is-listed": (page, event) => {
      const next = requestsPage(page, event)
      return isTold(event, "found") &&
        page.open !== undefined &&
        next.found?.requests.length === 0 &&
        !sheetOf(next)?.text
        ? {
            ...next,
            sheets: Object.fromEntries(
              Object.entries(next.sheets).filter(([id]) => id !== next.open),
            ),
          }
        : next
    },
    "unread-is-of-now": (page, event) => {
      const next = requestsPage(page, event)
      const was = sheetOf(page)?.unread
      const sheet = sheetOf(next)
      return isTold(event, "found") && was && sheet && next.open !== undefined
        ? {
            ...next,
            asking: next.asking.filter(({ about }) => about !== "text"),
            sheets: {
              ...next.sheets,
              [next.open]: { ...sheet, listed: listed("a", 1), unread: was },
            },
          }
        : next
    },
    "can-go-on": (page, event) =>
      isTold(event, "unread") && "ask" in event
        ? { ...page, asking: page.asking.filter(({ ask }) => ask !== event.ask) }
        : requestsPage(page, event),
  }
  for (const [name, rule] of Object.entries(broken))
    expect(
      explore(
        rule,
        name.startsWith("answer") ? start : name === "open-is-listed" ? {} : { a: 2 },
      ).violation?.invariant,
      name,
    ).toBe(name)
}, 60_000)

const told = (page: Page, about: Question["about"], what: Told): Page => {
  const ask = page.asking.find((one) => one.about === about)?.ask
  if (ask === undefined) throw new Error(`${about} is not asked`)
  return requestsPage(page, { ...what, ask })
}

it("[APITEST-006|test|every-order] starts with a request to the port that answers when no file has one", () => {
  const page = told(newPage, "find", found({}))
  expect(page.open).toBe(ownRequest)
  expect(sheetOf(page)?.text?.address).toBe("http://localhost:5173/")
  const text = typedOver(sheetOf(page)?.text ?? written("a", 1))
  const typed = requestsPage(page, { did: "type", text })
  const again = told(requestsPage(typed, { did: "look" }), "find", found(start))
  expect(again.open).toBe(ownRequest)
  const back = requestsPage(requestsPage(again, { did: "pick", id: "a" }), {
    did: "write_own",
  })
  expect(sheetOf(back)?.text).toEqual(text)
  expect(listedNow(back).map(({ id }) => id)).toEqual(["a", "b", ownRequest])
})

it("[APITEST-006|test|every-order] keeps what the person sees marked when the file loses it", () => {
  const opened = told(newPage, "find", found(start))
  const read = told(opened, "text", { told: "text", text: written("a", 1), mark: "1" })
  const gone = told(requestsPage(read, { did: "look" }), "find", found({ b: 1 }))
  expect(fileSays(gone, "a")).toBe("gone")
  expect(sheetOf(gone)?.text).toEqual(written("a", 1))
  const left = requestsPage(gone, { did: "pick", id: "b" })
  expect(listedNow(left).map(({ id }) => id)).toEqual(["b"])
  expect(isAsking(left, "text", "b")).toBe(true)
})

it("[APITEST-006|test|every-order] reads the open request again when the file no longer has what could not be shown", () => {
  const opened = told(newPage, "find", found({ a: 1 }))
  const refused = told(opened, "text", { told: "unread", why: "too_large" })
  const same = told(requestsPage(refused, { did: "look" }), "find", found({ a: 1 }))
  expect(isAsking(same, "text", "a")).toBe(false)
  const shorter = told(requestsPage(refused, { did: "look" }), "find", found({ a: 2 }))
  expect(isAsking(shorter, "text", "a")).toBe(true)
})

it("[APITEST-006|test|every-order] does not call a request gone that a list only has no room for", () => {
  const opened = told(newPage, "find", found(start))
  const read = told(opened, "text", { told: "text", text: written("a", 1), mark: "1" })
  const sent = requestsPage(read, { did: "send", id: "a", text: written("a", 1) })
  const answered = told(sent, "send", answerTo("a", written("a", 1)))
  const partial: Told = {
    told: "found",
    found: { requests: [listed("b", 1)], hasMore: true, ports: [] },
  }
  const looked = told(requestsPage(answered, { did: "look" }), "find", partial)
  expect(fileSays(looked, "a")).toBe("not_listed")
  const left = requestsPage(looked, { did: "pick", id: "b" })
  expect(sheetOf(left, "a")?.outcome).toBeDefined()
  const again = requestsPage(looked, { did: "read_again" })
  const kept = told(again, "text", { told: "text", text: written("a", 2), mark: "2" })
  expect(sheetOf(kept)?.text).toEqual(written("a", 2))
  expect(kept.asking).toEqual([])
  const gone = told(again, "text", { told: "unread", why: "gone" })
  expect(fileSays(gone, "a")).toBe("gone")
})

it("[APITEST-006|test|every-order] starts a request to the port that answers while the files can't be read", () => {
  const late: Told = { told: "not_found", why: "busy", ports: [5173] }
  const page = told(newPage, "find", late)
  expect(page.notFound).toBe("busy")
  expect(sheetOf(page)?.text?.address).toBe("http://localhost:5173/")
  const next = told(requestsPage(page, { did: "look" }), "find", found(start))
  expect(next.open).toBe(ownRequest)
  expect(listedNow(next).map(({ id }) => id)).toEqual(["a", "b", ownRequest])
  expect(told(newPage, "find", { told: "not_found", why: "busy" }).open).toBeUndefined()
})
