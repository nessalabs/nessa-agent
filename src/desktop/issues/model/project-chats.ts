import type { ComposerModel } from "../../model/composer-options"
import { matchesSearch } from "../../workspace/model/session-groups"
import type { SessionSummary } from "../../workspace/model/workspace-index"
import { phaseOf, type Reminders } from "../../reminders/model/reminders"

export type ChatsSort = "activity" | "name" | "created"

export const chatsSorts: readonly { readonly id: ChatsSort; readonly label: string }[] = [
  { id: "activity", label: "Last activity" },
  { id: "name", label: "Name, A to Z" },
  { id: "created", label: "Date created" },
]

export interface ChatsGroup {
  readonly id: "coordinator" | "due" | "needs-you" | "working" | "aside" | "earlier"
  readonly label: string
  readonly sessions: readonly SessionSummary[]
}

export const statusWords = { "needs-you": "Needs you", running: "Working" } as const

const newest = (a: SessionSummary, b: SessionSummary) => b.updatedAt - a.updatedAt

const orders: Readonly<
  Record<ChatsSort, (a: SessionSummary, b: SessionSummary) => number>
> = {
  activity: newest,
  name: (a, b) =>
    a.title.localeCompare(b.title, undefined, { sensitivity: "base" }) || newest(a, b),
  created: (a, b) => b.startedAt - a.startedAt || newest(a, b),
}

const noReminders: Reminders = new Map()

export function chatsGroups(
  sessions: readonly SessionSummary[],
  {
    project,
    lead,
    query,
    sort,
    models,
    reminders = noReminders,
    now = 0,
  }: {
    project: string
    lead: string | undefined
    query: string
    sort: ChatsSort
    models: readonly ComposerModel[]
    reminders?: Reminders
    now?: number
  },
): ChatsGroup[] {
  const order = orders[sort]
  const mine = sessions.filter(
    (session) => session.channelId === project && matchesSearch(session, query, models),
  )
  const others = mine.filter((session) => session.id !== lead)
  const rest = others.filter(({ id }) => phaseOf(reminders, id, now) === "none")
  const time = ({ id }: SessionSummary) => reminders.get(id) ?? Infinity
  const held = (phase: "aside" | "due") =>
    others
      .filter(({ id }) => phaseOf(reminders, id, now) === phase)
      .sort((a, b) => (time(a) === time(b) ? newest(a, b) : time(a) - time(b)))
  const groups: ChatsGroup[] = [
    {
      id: "coordinator",
      label: "Coordinator",
      sessions: mine.filter((session) => session.id === lead),
    },
    { id: "due", label: "Reminders", sessions: held("due") },
    {
      id: "needs-you",
      label: "Needs you",
      sessions: rest.filter((session) => session.status === "needs-you").sort(order),
    },
    {
      id: "working",
      label: "Working",
      sessions: rest.filter((session) => session.status === "running").sort(newest),
    },
    { id: "aside", label: "Set aside", sessions: held("aside") },
    {
      id: "earlier",
      label: "Earlier",
      sessions: rest.filter((session) => session.status === "idle").sort(order),
    },
  ]
  return groups.filter((group) => group.sessions.length > 0)
}

const waiting = ({ status }: SessionSummary) => (status === "needs-you" ? 0 : 1)

export function chatsShown(
  sessions: readonly SessionSummary[],
  project: string,
  most: number,
): readonly SessionSummary[] {
  return sessions
    .filter((session) => session.channelId === project)
    .sort((a, b) => waiting(a) - waiting(b) || newest(a, b))
    .slice(0, most)
}
