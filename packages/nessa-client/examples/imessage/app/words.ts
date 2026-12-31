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

export function glimpse(talk: MessageTalk): string | undefined {
  const { newest } = talk
  return newest && (reactionIn(newest) ?? saidIn(newest))
}

export function isAbout({ name, people }: MessageTalk, words: string): boolean {
  const wanted = words.trim().toLocaleLowerCase()
  const bare = (text: string) => text.toLocaleLowerCase().replace(/[\s().-]/g, "")
  return (
    [name, ...people.map((one) => one.name ?? "")].some((text) =>
      text.toLocaleLowerCase().includes(wanted),
    ) || people.some(({ address }) => bare(address).includes(bare(wanted) || wanted))
  )
}

const letters = new Intl.Segmenter(undefined, { granularity: "grapheme" })
const firstLetter = (word = "") =>
  letters.segment(word)[Symbol.iterator]().next().value?.segment ?? ""

export function initials(name: string): string | undefined {
  const words = name.split(/\s+/).filter((word) => /^\p{L}/u.test(word))
  const ends = words.length > 1 ? [words[0], words.at(-1)] : words
  return ends.map(firstLetter).join("").toLocaleUpperCase() || undefined
}

const emojis = new Map([
  ["loved", "❤️"],
  ["liked", "👍"],
  ["disliked", "👎"],
  ["laughed", "😂"],
  ["emphasized", "‼️"],
  ["questioned", "❓"],
])

export function emojiOf({ reaction }: MessageEntry): string {
  return reaction?.emoji ?? emojis.get(reaction?.kind ?? "") ?? "⭐️"
}

const weekday = new Intl.DateTimeFormat("en", { weekday: "long" })
const dayInYear = new Intl.DateTimeFormat("en", { month: "short", day: "numeric" })
const dayAndYear = new Intl.DateTimeFormat("en", { dateStyle: "medium" })

function dayOf(here: string, now: Date) {
  const [, date = "", time = ""] = here.split(" ")
  const at = new Date(`${date}T12:00:00`)
  if (Number.isNaN(at.getTime())) return undefined
  const noon = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 12)
  const ago = Math.round((noon.getTime() - at.getTime()) / 86_400_000)
  const sameYear = at.getFullYear() === now.getFullYear()
  const day =
    ago === 0
      ? "Today"
      : ago === 1
        ? "Yesterday"
        : ago > 1 && ago < 7
          ? weekday.format(at)
          : (sameYear ? dayInYear : dayAndYear).format(at)
  return { day, time }
}

export function when(here: string, now: Date): string {
  const told = dayOf(here, now)
  return told ? `${told.day} ${told.time}` : here
}

export function briefly(here: string, now: Date): string {
  const told = dayOf(here, now)
  if (!told) return here
  return told.day === "Today" ? told.time : told.day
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
