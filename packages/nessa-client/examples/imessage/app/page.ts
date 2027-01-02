import type { MessageTalk, NessaPage } from "@nessa/client"

import type { Desk, DeskState, Found, Reading, Shown } from "./desk"
import { openFaces } from "./faces"
import { linesOf, type Line } from "./thread"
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
} from "./words"

type Child = Node | string | undefined

function make<Tag extends keyof HTMLElementTagNameMap>(
  tag: Tag,
  className: string,
  ...children: readonly Child[]
): HTMLElementTagNameMap[Tag] {
  const element = document.createElement(tag)
  element.className = className
  element.append(...children.filter((child) => child !== undefined))
  return element
}

function button(text: string, press: () => void, className = "btn") {
  const made = make("button", className, text)
  made.type = "button"
  made.addEventListener("click", press)
  return made
}

const firstOf = (reading: Reading | undefined) =>
  reading?.kind === "read" ? reading.entries[0]?.messageId : undefined

const PERSON =
  "M12 12.2a4.1 4.1 0 1 0 0-8.2 4.1 4.1 0 0 0 0 8.2Zm0 2c-4.3 0-7.8 2.4-7.8 5.8h15.6c0-3.4-3.5-5.8-7.8-5.8Z"
const PEOPLE =
  "M8.6 11.8a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7Zm0 1.7c-3.7 0-6.6 2-6.6 5h13.2c0-3-2.9-5-6.6-5Zm7.6-1.7a2.9 2.9 0 1 0-1.7-5.3 5 5 0 0 1-.2 4.7c.5.4 1.2.6 1.9.6Zm0 1.7c-.4 0-.8 0-1.2.1 1.3 1.1 2 2.6 2 4.4h5c0-2.7-2.6-4.5-5.8-4.5Z"
const LENS =
  "M10.5 3.5a7 7 0 1 0 4.3 12.5l4.1 4.1 1.3-1.3-4.1-4.1a7 7 0 0 0-5.6-11.2Zm0 1.9a5.1 5.1 0 1 1 0 10.2 5.1 5.1 0 0 1 0-10.2Z"
const BACK = "M14.8 4.8 7.6 12l7.2 7.2 1.4-1.4-5.8-5.8 5.8-5.8Z"

function glyph(path: string) {
  const space = "http://www.w3.org/2000/svg"
  const drawing = document.createElementNS(space, "svg")
  drawing.setAttribute("viewBox", "0 0 24 24")
  drawing.setAttribute("aria-hidden", "true")
  const line = document.createElementNS(space, "path")
  line.setAttribute("d", path)
  drawing.append(line)
  return drawing
}

const asks = [
  "Did Mia say when dinner is?",
  "Who is waiting for an answer from me?",
  "What did the landlord write last week?",
]

export function showPage({
  main,
  desk,
  nessa,
  clock,
}: {
  readonly main: HTMLElement
  readonly desk: Desk
  readonly clock: () => number
  readonly nessa: Pick<NessaPage, "theme" | "onTheme" | "pick"> & {
    readonly client: {
      readonly messages: Pick<NessaPage["client"]["messages"], "getPerson">
    }
  }
}): void {
  const now = () => new Date(clock())
  const search = make("input", "")
  search.type = "search"
  search.placeholder = "Search"
  search.maxLength = 256
  search.spellcheck = false
  search.autocomplete = "off"
  search.autocapitalize = "off"
  search.setAttribute("autocorrect", "off")
  search.setAttribute("aria-label", "Search conversations")
  const list = make("div", "list")
  const side = make("nav", "talks", make("label", "search", glyph(LENS), search), list)
  side.setAttribute("aria-label", "Conversations")
  const talk = make("section", "talk")
  const beside = window.matchMedia?.("(min-width: 621px)")
  let drawn: DeskState | undefined
  let byHand = false

  const wear = (theme: NessaPage["theme"]) => {
    document.documentElement.dataset.theme = theme
  }
  wear(nessa.theme)
  nessa.onTheme(wear)

  const drawPicture = (face: HTMLElement, source: string) => {
    const picture = make("img", "")
    picture.alt = ""
    picture.addEventListener("error", () => picture.remove())
    picture.src = source
    face.append(picture)
  }
  const faces = openFaces(nessa.client.messages.getPerson, (address, picture) => {
    for (const face of Array.from(main.querySelectorAll<HTMLElement>("[data-face]")))
      if (face.dataset.face === address) drawPicture(face, picture)
  })
  const inSight =
    typeof IntersectionObserver === "undefined"
      ? undefined
      : new IntersectionObserver((seen) => {
          for (const { isIntersecting, target } of seen) {
            if (!isIntersecting) continue
            inSight?.unobserve(target)
            faces.ask((target as HTMLElement).dataset.face ?? "")
          }
        })

  function refill(place: HTMLElement, ...children: readonly (Node | string)[]) {
    for (const face of Array.from(place.querySelectorAll("[data-face]")))
      inSight?.unobserve(face)
    place.replaceChildren(...children)
  }

  function faceOf(name: string, address: string | undefined): HTMLElement {
    const letters = initials(name)
    const face = make(
      "span",
      "face",
      letters && address !== undefined
        ? letters
        : glyph(address === undefined ? PEOPLE : PERSON),
    )
    face.setAttribute("aria-hidden", "true")
    if (address === undefined) return face
    face.dataset.face = address
    const picture = faces.of(address)
    if (picture) drawPicture(face, picture)
    else if (inSight) inSight.observe(face)
    else faces.ask(address)
    return face
  }

  const faceOfTalk = (one: MessageTalk) =>
    faceOf(one.name, one.group ? undefined : (one.people[0]?.address ?? one.name))

  const again = (text: string) => button(text, () => void desk.load())

  const allow = async () => {
    try {
      const allowed = await nessa.pick({ kind: "access", to: "messages" })
      if (allowed) void desk.load()
    } catch {
      byHand = true
      draw()
    }
  }

  function notice(shown: Exclude<Shown, { kind: "talks" }>): Node {
    if (shown.kind === "looking") return make("p", "quiet", "Looking for your messages…")
    if (shown.kind === "failed")
      return make(
        "div",
        "notice",
        make(
          "h1",
          "",
          shown.code === "not_allowed"
            ? "iMessage is not allowed to read your messages"
            : "Your messages can’t be read now",
        ),
        make(
          "p",
          "",
          shown.code === "not_allowed"
            ? "Turn it on for iMessage in Settings, under Plugins."
            : "Nothing was changed. Try again in a moment.",
        ),
        again("Try again"),
      )
    if (shown.access.missing === "full_disk_access" && !byHand)
      return make(
        "div",
        "notice",
        make("h1", "", "Let Nessa read your messages"),
        make(
          "p",
          "",
          "macOS calls this Full Disk Access and it covers all your files. Nessa uses it only for your messages. Other programs on this Mac can ask Nessa for them.",
        ),
        button("Allow", () => void allow(), "btn main"),
      )
    const { title, steps, program } = missingWords(shown.access)
    const list = make(
      steps.length > 1 ? "ol" : "ul",
      "steps",
      ...steps.map((step) => make("li", "", step)),
    )
    return make(
      "div",
      "notice",
      make("h1", "", title),
      list,
      program ? make("code", "program", program) : undefined,
      again("Check again"),
    )
  }

  function talkRow(one: MessageTalk): Node {
    const at = one.newest?.at ?? one.last
    const unread = unreadWords(one)
    const row = button("", () => void desk.open(one.talkId), "row")
    if (desk.state().open?.talkId === one.talkId) row.setAttribute("aria-current", "true")
    row.dataset.talk = one.talkId
    row.append(
      faceOfTalk(one),
      make("span", "name", one.name),
      ...(unread ? [" ", make("span", "unread", make("span", "hidden", unread))] : []),
      " ",
      make("time", "", at && briefly(at.here, now())),
      " ",
      make("span", "glimpse", glimpse(one)),
    )
    return row
  }

  function lineOf(
    { entry, reactions, afterPause, starts, ends }: Line,
    group: boolean,
  ): readonly Node[] {
    const words = entry.reaction ? undefined : saidIn(entry)
    const by = entry.from && (entry.from.name ?? entry.from.address)
    const bubble =
      words === undefined
        ? make("p", "reaction", reactionIn(entry) ?? "A message that can’t be shown")
        : make("p", "bubble", words)
    bubble.title = when(entry.at.here, now())
    if (reactions.length > 0)
      bubble.append(
        make(
          "span",
          "tapbacks",
          ...reactions.map((one) => {
            const who = one.fromMe ? "You" : (one.from?.name ?? one.from?.address ?? "")
            const tapback = make("span", "", emojiOf(one))
            tapback.setAttribute("role", "img")
            tapback.setAttribute("aria-label", `${who}: ${reactionIn(one) ?? ""}`)
            return tapback
          }),
        ),
      )
    const said = make(
      "li",
      entry.fromMe ? "mine" : "theirs",
      group && by && starts ? make("b", "", by) : undefined,
      group && by && ends ? faceOf(by, entry.from?.address) : undefined,
      bubble,
    )
    said.dataset.message = entry.messageId
    said.classList.toggle("starts", starts)
    said.classList.toggle("ends", ends)
    said.classList.toggle("tapped", reactions.length > 0)
    return afterPause
      ? [make("li", "pause", make("time", "", when(entry.at.here, now()))), said]
      : [said]
  }

  function readingNow(one: MessageTalk | undefined, reading: Reading): readonly Child[] {
    if (reading.kind === "looking") return [make("p", "quiet", "Reading…")]
    if (reading.kind === "failed")
      return [
        make(
          "div",
          "notice",
          make("p", "", "This conversation can’t be read now."),
          button("Try again", () => {
            if (one) void desk.open(one.talkId)
          }),
        ),
      ]
    const more =
      reading.before &&
      button(
        reading.more === "failed" ? "Try again" : "Show earlier",
        () => void desk.earlier(),
        "btn earlier",
      )
    if (more && reading.more === "looking") more.disabled = true
    return [
      more || undefined,
      make(
        "ol",
        one?.group ? "entries group" : "entries",
        ...linesOf(reading.entries).flatMap((line) => lineOf(line, one?.group ?? false)),
      ),
    ]
  }

  function underTheTalks(
    listed: Extract<Shown, { kind: "talks" }>,
    found: Found | undefined,
  ): string | undefined {
    if (!found) {
      if (listed.talks.length === 0) return "No conversations yet."
      return listed.complete ? undefined : "Search to find older ones."
    }
    if (found.kind === "failed") return "Older conversations can’t be searched now."
    if (found.kind === "looking") return found.talks.length > 0 ? undefined : "Searching…"
    if (found.talks.length === 0) return "Nobody found."
    return found.complete ? undefined : "Type more to find older ones."
  }

  function drawList(
    listed: Extract<Shown, { kind: "talks" }>,
    found: Found | undefined,
    afresh: boolean,
  ) {
    const { talks } = found ?? listed
    const under = underTheTalks(listed, found)
    const focused = (document.activeElement as HTMLElement | null)?.dataset.talk
    const top = list.scrollTop
    refill(
      list,
      ...talks.map(talkRow),
      ...(under === undefined ? [] : [make("p", "quiet", under)]),
    )
    list.scrollTop = afresh ? 0 : top
    for (const row of Array.from(list.querySelectorAll<HTMLElement>("[data-talk]")))
      if (row.dataset.talk === focused) row.focus({ preventScroll: true })
  }

  function headOf(one: MessageTalk | undefined): Node {
    const back = button("", () => desk.leave(), "back")
    back.setAttribute("aria-label", "Back")
    back.append(glyph(BACK))
    return make(
      "header",
      "",
      back,
      one ? faceOfTalk(one) : undefined,
      make("h1", "", one?.name ?? ""),
      one && !one.group
        ? make("span", "address", one.people.map(({ address }) => address).join(", "))
        : undefined,
    )
  }

  function draw() {
    const state = desk.state()
    const { shown, found, open } = state
    if (shown.kind !== "talks") {
      faces.forget()
      refill(talk)
      refill(list)
      main.replaceChildren(notice(shown))
      drawn = state
      return
    }
    const [newest] = shown.talks
    if (!open && newest && beside?.matches) {
      void desk.open(newest.talkId)
      return
    }
    if (
      shown !== drawn?.shown ||
      found !== drawn.found ||
      open?.talkId !== drawn.open?.talkId
    ) {
      if (shown !== drawn?.shown) faces.again()
      drawList(shown, found, found?.words !== drawn?.found?.words)
    }
    main.classList.toggle("reading", open !== undefined)
    if (open !== drawn?.open || !talk.hasChildNodes()) {
      const same =
        open?.talkId === drawn?.open?.talkId && drawn?.open?.reading.kind === "read"
      const top = talk.scrollTop
      const fromEnd = talk.scrollHeight - top
      const atEnd = fromEnd - talk.clientHeight < 40
      const grewAbove = firstOf(open?.reading) !== firstOf(drawn?.open?.reading)
      const one = open?.talk
      if (open)
        refill(
          talk,
          headOf(one),
          ...readingNow(one, open.reading).filter((child) => child !== undefined),
        )
      else
        refill(
          talk,
          make(
            "div",
            "notice",
            make("h1", "", "Ask in any chat"),
            make("ul", "asks", ...asks.map((ask) => make("li", "", ask))),
            make(
              "p",
              "",
              "An agent reads only what it looks up. Nothing is sent from here.",
            ),
          ),
        )
      if (!same || (atEnd && !grewAbove)) talk.scrollTop = talk.scrollHeight
      else talk.scrollTop = grewAbove ? talk.scrollHeight - fromEnd : top
    }
    if (!main.contains(side)) main.replaceChildren(side, talk)
    drawn = state
  }

  search.addEventListener("input", () => desk.search(search.value))
  beside?.addEventListener("change", draw)
  desk.onChange(draw)
  draw()
}
