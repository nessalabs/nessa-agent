import type { MessageEntry, MessagesAccess, MessageTalk } from "@nessa/client"

const reactions = new Map([
  ["loved", "Loved a message"],
  ["liked", "Liked a message"],
  ["disliked", "Disliked a message"],
  ["laughed", "Laughed at a message"],
  ["emphasized", "Emphasized a message"],
  ["questioned", "Questioned a message"],
])

export function reactionIn(entry: MessageEntry): string | undefined {
  if (entry.reaction) {
    const { kind, emoji } = entry.reaction
    if (emoji) return `Reacted ${emoji}`
    return reactions.get(kind) ?? "Reacted to a message"
  }
  return undefined
}

export function saidIn(entry: MessageEntry): string | undefined {
  const said = [entry.text, ...entry.files.map((file) => file.name)].filter(Boolean)
  return said.length > 0 ? said.join("\n") : undefined
}

const dayInYear = new Intl.DateTimeFormat("en", { month: "short", day: "numeric" })
const dayAndYear = new Intl.DateTimeFormat("en", { dateStyle: "medium" })

export function when(here: string, latest = here): string {
  const [, date = "", time = ""] = here.split(" ")
  const at = new Date(`${date}T12:00:00`)
  if (Number.isNaN(at.getTime())) return here
  const [, latestDate = ""] = latest.split(" ")
  const sameYear = date.slice(0, 4) === latestDate.slice(0, 4)
  return `${(sameYear ? dayInYear : dayAndYear).format(at)}, ${time}`
}

export function briefly(here: string, latest = here): string {
  const [, date = ""] = here.split(" ")
  const [, latestDate = ""] = latest.split(" ")
  const words = when(here, latest)
  return date.slice(0, 4) === latestDate.slice(0, 4)
    ? words
    : words.slice(0, words.lastIndexOf(","))
}

export function unreadWords(talk: MessageTalk): string | undefined {
  if (talk.unread === 0) return undefined
  return `${talk.unread} unread`
}

export function missingWords({ missing, program }: MessagesAccess): {
  readonly title: string
  readonly steps: readonly string[]
  readonly program?: string
} {
  if (missing === "full_disk_access")
    return {
      title: "Let Nessa Messages read your messages",
      steps: [
        "Open System Settings, then Privacy & Security, then Full Disk Access.",
        "Press + and choose Nessa Messages, the small app that reads them. Nessa itself doesn’t need this access.",
        "Come back here.",
      ],
      program,
    }
  if (missing === "messages")
    return {
      title: "No messages on this Mac yet",
      steps: ["Open Messages, sign in, and come back here."],
    }
  return {
    title: "Your messages are on a Mac",
    steps: ["Nessa runs on another kind of computer here, so it can’t read them."],
  }
}
