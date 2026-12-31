import {
  sameText,
  type Answer,
  type Found,
  type Listed,
  type LookRefusal,
  type NotAnswered,
  type RequestText,
  type TextRefusal,
} from "./request"

export const ownRequest = "own"

export type Question =
  | { readonly ask: number; readonly about: "find" }
  | { readonly ask: number; readonly about: "text"; readonly id: string }
  | {
      readonly ask: number
      readonly about: "send"
      readonly id: string
      readonly text: RequestText
    }

export type Outcome =
  | { readonly sent: RequestText; readonly answer: Answer }
  | { readonly sent: RequestText; readonly refused: NotAnswered }

export interface Sheet {
  readonly listed: Listed
  readonly read?: RequestText
  readonly text?: RequestText
  readonly unread?: TextRefusal
  readonly outcome?: Outcome
}

export interface Page {
  readonly asks: number
  readonly asking: readonly Question[]
  readonly found?: Found
  readonly notFound?: LookRefusal
  readonly open?: string
  readonly sheets: Readonly<Record<string, Sheet>>
}

export type Did =
  | { readonly did: "look" }
  | { readonly did: "pick"; readonly id: string }
  | { readonly did: "write_own" }
  | { readonly did: "read_again" }
  | { readonly did: "type"; readonly text: RequestText }
  | { readonly did: "send"; readonly id: string; readonly text: RequestText }

export type Told =
  | { readonly told: "found"; readonly found: Found }
  | {
      readonly told: "not_found"
      readonly why: LookRefusal
      readonly ports?: readonly number[]
    }
  | { readonly told: "text"; readonly text: RequestText; readonly mark: string }
  | { readonly told: "unread"; readonly why: TextRefusal }
  | { readonly told: "answered"; readonly answer: Answer }
  | { readonly told: "not_answered"; readonly refused: NotAnswered }

export type PageEvent = Did | (Told & { readonly ask: number })

export const newPage: Page = {
  asks: 1,
  asking: [{ ask: 1, about: "find" }],
  sheets: {},
}

const without = <Value extends object, Key extends keyof Value>(
  value: Value,
  ...keys: readonly Key[]
): Omit<Value, Key> =>
  Object.fromEntries(
    Object.entries(value).filter(([key]) => !keys.some((gone) => gone === key)),
  ) as Omit<Value, Key>

export const sheetOf = (page: Page, id = page.open): Sheet | undefined =>
  id !== undefined && Object.hasOwn(page.sheets, id) ? page.sheets[id] : undefined

export const isAsking = (
  { asking }: Page,
  about: "text" | "send",
  id: string | undefined,
): boolean => asking.some((one) => one.about === about && one.id === id)

const ownFirst = (ports: readonly number[]): RequestText => ({
  method: "GET",
  address: `http://localhost:${ports[0] ?? 3000}/`,
  headers: "",
  body: "",
})

export const isTyped = ({ read, text }: Sheet) =>
  text !== undefined && (read === undefined || !sameText(read, text))

const isInFiles = ({ found }: Page, id: string) =>
  id === ownRequest || found?.requests.some((one) => one.id === id) === true

export const fileSays = (
  page: Page,
  id: string,
): "same" | "other" | "gone" | "not_listed" => {
  if (id === ownRequest) return "same"
  const now = page.found?.requests.find((one) => one.id === id)
  if (now === undefined) {
    const isPartial = page.found?.hasMore && sheetOf(page, id)?.unread !== "gone"
    return isPartial ? "not_listed" : "gone"
  }
  return now.mark === sheetOf(page, id)?.listed.mark ? "same" : "other"
}

const withSheet = (page: Page, id: string, sheet: Sheet): Page => ({
  ...page,
  sheets: { ...page.sheets, [id]: sheet },
})

const asks = (
  page: Page,
  question: {
    [About in Question["about"]]: Omit<Extract<Question, { about: About }>, "ask">
  }[Question["about"]],
): Page => {
  const ask = page.asks + 1
  return { ...page, asks: ask, asking: [...page.asking, { ...question, ask }] }
}

const looks = (page: Page): Page =>
  asks(
    {
      ...without(page, "notFound"),
      asking: page.asking.filter(({ about }) => about !== "find"),
    },
    { about: "find" },
  )

const reads = (page: Page, id: string): Page =>
  isAsking(page, "text", id) ? page : asks(page, { about: "text", id })

const stopsReading = (page: Page, id: string): Page => ({
  ...page,
  asking: page.asking.filter((one) => one.about !== "text" || one.id !== id),
})

const isLeft = (page: Page, id: string, sheet: Sheet) => {
  if (id === page.open || isTyped(sheet) || isAsking(page, "send", id)) return true
  return sheet.outcome !== undefined && fileSays(page, id) !== "gone"
}

const cleared = (page: Page): Page => ({
  ...page,
  sheets: Object.fromEntries(
    Object.entries(page.sheets).filter(
      ([id, sheet]) =>
        id === ownRequest || fileSays(page, id) === "same" || isLeft(page, id, sheet),
    ),
  ),
})

const settled = (page: Page): Page => ({
  ...page,
  sheets: Object.fromEntries(
    Object.entries(page.sheets).map(([id, sheet]) => [
      id,
      sheet.text !== undefined && fileSays(page, id) === "same"
        ? without(sheet, "unread")
        : sheet,
    ]),
  ),
})

const readsWhatChanged = (page: Page): Page => {
  const { open } = page
  const sheet = sheetOf(page)
  const listed = page.found?.requests.find((one) => one.id === open)
  if (open === undefined || sheet?.unread === undefined || listed === undefined)
    return page
  const isAsBefore = listed.mark === sheet.listed.mark && sheet.unread !== "gone"
  if (sheet.text !== undefined || isAsBefore) return page
  return reads(withSheet(page, open, { ...sheet, listed }), open)
}

const opens = (page: Page, id: string): Page => {
  const next = cleared({ ...page, open: id })
  const sheet = sheetOf(next, id)
  if (sheet?.text !== undefined) return next
  const listed = page.found?.requests.find((one) => one.id === id) ?? sheet?.listed
  if (listed === undefined) return page
  return reads(withSheet(next, id, { listed }), id)
}

const writesOwn = (page: Page, ports = page.found?.ports ?? []): Page => {
  if (sheetOf(page, ownRequest)) return cleared({ ...page, open: ownRequest })
  const text = ownFirst(ports)
  const { method, address } = text
  const listed = { id: ownRequest, method, address, mark: "" }
  return withSheet(cleared({ ...page, open: ownRequest }), ownRequest, { listed, text })
}

const hears = (page: Page, asked: Question, told: Told): Page => {
  const now = {
    ...page,
    asking: page.asking.filter(({ ask }) => ask !== asked.ask),
  }
  if (asked.about === "find") {
    if (told.told === "not_found") {
      const next = { ...now, notFound: told.why }
      return next.open === undefined && told.ports && told.ports.length > 0
        ? writesOwn(next, told.ports)
        : next
    }
    if (told.told !== "found") return page
    const next = readsWhatChanged(settled(cleared({ ...now, found: told.found })))
    if (next.open !== undefined) return next
    const first = told.found.requests[0]
    if (first) return opens(next, first.id)
    return (told.found.ports?.length ?? 0) > 0 ? writesOwn(next) : next
  }
  const sheet = sheetOf(page, asked.id)
  if (sheet === undefined) return now
  if (asked.about === "text") {
    if (told.told === "text") {
      const listed = { ...sheet.listed, mark: told.mark }
      const { text } = told
      const next = withSheet(now, asked.id, {
        ...without(sheet, "unread"),
        listed,
        read: text,
        text,
      })
      const says = fileSays(next, asked.id)
      return says === "same" || says === "not_listed" ? next : looks(next)
    }
    if (told.told !== "unread") return page
    const next = settled(withSheet(now, asked.id, { ...sheet, unread: told.why }))
    return told.why === "gone" && isInFiles(page, asked.id)
      ? looks(next)
      : readsWhatChanged(next)
  }
  if (told.told === "answered")
    return withSheet(now, asked.id, {
      ...sheet,
      outcome: { sent: asked.text, answer: told.answer },
    })
  if (told.told === "not_answered")
    return withSheet(now, asked.id, {
      ...sheet,
      outcome: { sent: asked.text, refused: told.refused },
    })
  return page
}

export function requestsPage(page: Page, event: PageEvent): Page {
  if ("told" in event) {
    const asked = page.asking.find(({ ask }) => ask === event.ask)
    return asked ? hears(page, asked, event) : page
  }
  const sheet = sheetOf(page)
  switch (event.did) {
    case "look":
      return looks(page)
    case "pick":
      return isInFiles(page, event.id) || sheetOf(page, event.id)
        ? opens(page, event.id)
        : page
    case "write_own":
      return writesOwn(page)
    case "read_again":
      return page.open === undefined || page.open === ownRequest
        ? page
        : reads(page, page.open)
    case "type":
      return page.open === undefined || sheet?.text === undefined
        ? page
        : withSheet(stopsReading(page, page.open), page.open, {
            ...sheet,
            text: event.text,
          })
    case "send":
      return event.id === page.open &&
        sheet?.text !== undefined &&
        sameText(sheet.text, event.text) &&
        !isAsking(page, "send", event.id)
        ? asks(page, { about: "send", id: event.id, text: event.text })
        : page
  }
}

export const listedNow = (page: Page): readonly Listed[] => {
  const inFiles = page.found?.requests ?? []
  const ids = new Set(inFiles.map(({ id }) => id))
  const kept = Object.entries(page.sheets).filter(([id]) => !ids.has(id))
  return [...inFiles, ...kept.map(([, { listed }]) => listed)]
}
