import type { MessageEntry, MessageTalk, NessaPage } from "@nessa/client"

import type { Desk, DeskState, Reading, Shown } from "./desk"
import { briefly, missingWords, reactionIn, saidIn, unreadWords, when } from "./words"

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

const asks = [
  "Did Mia say when dinner is?",
  "Who is waiting for an answer from me?",
  "What did the landlord write last week?",
]

export function showPage({
  main,
  desk,
  nessa,
}: {
  readonly main: HTMLElement
  readonly desk: Desk
  readonly nessa: Pick<NessaPage, "theme" | "onTheme" | "pick">
}): void {
  const side = make("nav", "talks")
  side.setAttribute("aria-label", "Conversations")
  const talk = make("section", "talk")
  let drawn: DeskState | undefined
  let byHand = false

  const wear = (theme: NessaPage["theme"]) => {
    document.documentElement.dataset.theme = theme
  }
  wear(nessa.theme)
  nessa.onTheme(wear)

  const latest = () => {
    const { shown } = desk.state()
    return shown.kind === "talks" ? shown.talks[0]?.last?.here : undefined
  }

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
        make("h1", "", "Let Nessa Messages read your messages"),
        make(
          "p",
          "",
          "Only this small app gets the access, not Nessa. Other programs on this Mac can ask it too.",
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
    const unread = unreadWords(one)
    const row = button("", () => void desk.open(one.talkId), "row")
    if (desk.state().open?.talkId === one.talkId) row.setAttribute("aria-current", "true")
    row.dataset.talk = one.talkId
    const badge = make("span", "unread", unread && `${one.unread}`)
    if (unread) badge.setAttribute("aria-label", unread)
    row.append(
      make("span", "name", one.name),
      ...(unread ? [badge] : []),
      make("time", "", one.last ? briefly(one.last.here, latest()) : undefined),
    )
    return row
  }

  function entry(one: MessageEntry, group: boolean): Node {
    const words = reactionIn(one) === undefined ? saidIn(one) : undefined
    const said = make(
      "li",
      one.fromMe ? "mine" : "theirs",
      group && one.from ? make("b", "", one.from.name ?? one.from.address) : undefined,
      words === undefined
        ? make("p", "reaction", reactionIn(one) ?? "A message that can’t be shown")
        : make("p", "bubble", words),
      make("time", "", when(one.at.here, latest())),
    )
    said.dataset.message = one.messageId
    return said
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
        "entries",
        ...reading.entries.map((said) => entry(said, one?.group ?? false)),
      ),
    ]
  }

  function draw() {
    const state = desk.state()
    const { shown, open } = state
    if (shown.kind !== "talks") {
      main.replaceChildren(notice(shown))
      drawn = state
      return
    }
    if (shown !== drawn?.shown || open?.talkId !== drawn?.open?.talkId) {
      const focused = (document.activeElement as HTMLElement | null)?.dataset.talk
      const top = side.scrollTop
      side.replaceChildren(
        ...(shown.talks.length > 0
          ? shown.talks.map(talkRow)
          : [make("p", "quiet", "No conversations yet.")]),
      )
      side.scrollTop = top
      for (const row of Array.from(side.querySelectorAll<HTMLElement>("[data-talk]")))
        if (row.dataset.talk === focused) row.focus({ preventScroll: true })
    }
    main.classList.toggle("reading", open !== undefined)
    if (open !== drawn?.open || !talk.hasChildNodes()) {
      const same =
        open?.talkId === drawn?.open?.talkId && drawn?.open?.reading.kind === "read"
      const fromEnd = talk.scrollHeight - talk.scrollTop
      const one = shown.talks.find(({ talkId }) => talkId === open?.talkId)
      if (open)
        talk.replaceChildren(
          make(
            "header",
            "",
            button("Back", () => desk.leave(), "btn back"),
            make("h1", "", one?.name ?? ""),
            one && !one.group
              ? make(
                  "span",
                  "address",
                  one.people.map(({ address }) => address).join(", "),
                )
              : undefined,
          ),
          ...readingNow(one, open.reading).filter((child) => child !== undefined),
        )
      else
        talk.replaceChildren(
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
      talk.scrollTop = same ? talk.scrollHeight - fromEnd : talk.scrollHeight
    }
    if (!main.contains(side)) main.replaceChildren(side, talk)
    drawn = state
  }

  desk.onChange(draw)
  draw()
}
