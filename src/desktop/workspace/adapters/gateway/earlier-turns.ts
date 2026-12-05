import type {
  ConversationEarlier,
  ConversationMessage,
  ConversationPoint,
  ConversationTool,
  ConversationView,
} from "@nessa/client"

type Handoff = ConversationView["handoffs"][number]

export interface HeldTurn {
  readonly message: ConversationMessage
  readonly tools: readonly ConversationTool[]
}

export interface EarlierTurns {
  readonly turns: ReadonlyMap<number, HeldTurn>
  readonly forks?: readonly Handoff[]
  readonly truncated: boolean
}

export interface Unread {
  readonly runs: readonly { readonly from: number; readonly to: number }[]
  readonly heads: readonly number[]
}

export type ViewWithEarlier = ConversationView & { readonly unread: Unread }

export const noTurns: EarlierTurns = { turns: new Map(), truncated: false }
export const nothingUnread: Unread = { runs: [], heads: [] }

/** Where `message` starts: inside its turn when it starts partway. */
export function startOf(message: ConversationMessage): ConversationPoint {
  return message.startsAt === undefined
    ? { executionId: message.executionId }
    : { executionId: message.executionId, at: message.startsAt }
}

/** Where `point` falls in its turn, comparable within that turn. */
const placeOf = (point: ConversationPoint) =>
  point.at === undefined ? -1 : point.at.part * 2 ** 32 + point.at.byte

export function samePoint(a: ConversationPoint, b: ConversationPoint): boolean {
  return (
    a.executionId === b.executionId &&
    a.at?.part === b.at?.part &&
    a.at?.byte === b.at?.byte
  )
}

/**
 * Pieces of turns, oldest first: `newer` after `older`, a turn split between
 * them one message again. The newer piece starts where the older ends, so a
 * part it cut partway joins the older piece's last part. The joined turn
 * says what the newer piece says of it now — its status, its error — and
 * keeps the person's message and start from the older.
 */
export function joined(
  older: readonly ConversationMessage[],
  newer: readonly ConversationMessage[],
): ConversationMessage[] {
  const last = older.at(-1)
  const first = newer[0]
  if (!last || !first || last.executionId !== first.executionId)
    return [...older, ...newer]
  // Not a piece of it: the same turn whole again, which says it all.
  if (first.startsAt === undefined) return [...older.slice(0, -1), ...newer]
  const parts = [...last.parts]
  let rest = first.parts
  const split = parts.at(-1)
  if (first.startsAt.byte > 0 && split && rest[0]) {
    parts[parts.length - 1] = { ...split, text: split.text + rest[0].text }
    rest = rest.slice(1)
  }
  const { startsAt: _cut, ...current } = first
  const whole: ConversationMessage = {
    ...current,
    parts: [...parts, ...rest],
    userText: last.userText,
    attachments: last.attachments,
    files: last.files,
    ...(last.uploads === undefined ? {} : { uploads: last.uploads }),
    ...(last.app === undefined ? {} : { app: last.app }),
    ...(last.startsAt === undefined ? {} : { startsAt: last.startsAt }),
  }
  return [...older.slice(0, -1), whole, ...newer.slice(1)]
}

const toolKey = (tool: ConversationTool) =>
  JSON.stringify([tool.executionId, tool.toolId])

/** `older` then `newer`, a call listed in both as `newer` says it is now. */
export function joinedTools(
  older: readonly ConversationTool[],
  newer: readonly ConversationTool[],
): ConversationTool[] {
  const current = new Set(newer.map(toolKey))
  return [...older.filter((tool) => !current.has(toolKey(tool))), ...newer]
}

export function withPage(
  held: EarlierTurns,
  page: ConversationEarlier,
  end?: ConversationPoint,
): EarlierTurns | undefined {
  const turns = new Map(held.turns)
  const calls = new Map<string, ConversationTool[]>()
  for (const tool of page.tools) {
    const list = calls.get(tool.executionId) ?? []
    list.push(tool)
    calls.set(tool.executionId, list)
  }
  for (const message of page.messages) {
    const read: HeldTurn = { message, tools: calls.get(message.executionId) ?? [] }
    const was = turns.get(message.turn)
    if (!was) {
      turns.set(message.turn, read)
      continue
    }
    if (was.message.executionId !== message.executionId) return undefined
    const head =
      end !== undefined &&
      end.at !== undefined &&
      message.executionId === end.executionId &&
      was.message.startsAt !== undefined &&
      samePoint(end, startOf(was.message))
    if (head) turns.set(message.turn, joinedTurn(read, was))
    else if (startsEarlier(message, was.message)) turns.set(message.turn, read)
  }
  const first = page.messages[0]
  const reachedStart =
    !page.more && first !== undefined && first.turn === 0 && first.startsAt === undefined
  return {
    turns,
    ...(reachedStart
      ? { forks: page.handoffs }
      : held.forks
        ? { forks: held.forks }
        : {}),
    truncated: held.truncated || page.truncated,
  }
}

function startsEarlier(a: ConversationMessage, b: ConversationMessage): boolean {
  if (b.startsAt === undefined) return false
  if (a.startsAt === undefined) return true
  return placeOf(startOf(a)) < placeOf(startOf(b))
}

function joinedTurn(head: HeldTurn, rest: HeldTurn): HeldTurn {
  const [message] = joined([head.message], [rest.message])
  return { message: message ?? rest.message, tools: joinedTools(head.tools, rest.tools) }
}

export function absorbed(
  held: EarlierTurns,
  previous: ConversationView | undefined,
  view: ConversationView,
): EarlierTurns {
  const first = view.messages[0]
  if (!first) return held
  let turns: Map<number, HeldTurn> | undefined
  const edit = () => (turns ??= new Map(held.turns))
  for (const place of held.turns.keys())
    if (place > first.turn || (place === first.turn && first.startsAt === undefined))
      edit().delete(place)
  if (previous && !previous.truncated) {
    const listed = new Set(view.messages.map((message) => message.executionId))
    for (const message of previous.messages) {
      if (
        message.turn === first.turn &&
        message.executionId === first.executionId &&
        first.startsAt !== undefined
      ) {
        if (samePoint(startOf(message), startOf(first))) continue
        const was = (turns ?? held.turns).get(message.turn)
        const cut = startsEarlier(message, first)
          ? headBefore(previous, message, startOf(first))
          : undefined
        const head =
          cut && message.startsAt === undefined
            ? cut
            : cut && was && was.message.executionId === message.executionId
              ? joinedTurn(was, cut)
              : undefined
        if (head) edit().set(message.turn, head)
        else if (was) edit().delete(message.turn)
        continue
      }
      if (message.turn >= first.turn || listed.has(message.executionId)) continue
      const read: HeldTurn = {
        message,
        tools: previous.tools.filter((tool) => tool.executionId === message.executionId),
      }
      const was = (turns ?? held.turns).get(message.turn)
      if (!was) edit().set(message.turn, read)
      else if (
        was.message.executionId === message.executionId &&
        message.startsAt !== undefined &&
        was.message.startsAt === undefined &&
        !samePoint(startOf(message), startOf(was.message))
      )
        edit().set(message.turn, joinedTurn(was, read))
      else if (
        was.message.executionId === message.executionId &&
        startsEarlier(message, was.message)
      )
        edit().set(message.turn, read)
    }
  }
  return turns ? { ...held, turns } : held
}

export function withEarlier(view: ConversationView, held: EarlierTurns): ViewWithEarlier {
  const first = view.messages[0]
  if (!first) return { ...view, unread: nothingUnread }
  const runs: { from: number; to: number }[] = []
  const heads: number[] = []
  const messages: ConversationMessage[] = []
  const tools: ConversationTool[] = []
  const unread = (from: number, to: number) => {
    if (to <= from) return
    const last = runs.at(-1)
    if (last && last.to === from) last.to = to
    else runs.push({ from, to })
  }
  const places = [...held.turns.keys()]
    .filter((place) => place < first.turn)
    .sort((a, b) => a - b)
  let next = 0
  for (const place of places) {
    const turn = held.turns.get(place)!
    unread(next, place)
    if (turn.message.startsAt !== undefined) heads.push(place)
    messages.push(turn.message)
    tools.push(...turn.tools)
    next = place + 1
  }
  unread(next, first.turn)
  const head = held.turns.get(first.turn)
  let listed = view.messages
  let listedTools = view.tools
  if (
    head &&
    first.startsAt !== undefined &&
    head.message.executionId === first.executionId
  ) {
    const joinedFirst = joinedTurn(head, {
      message: first,
      tools: view.tools.filter((tool) => tool.executionId === first.executionId),
    })
    listed = [joinedFirst.message, ...view.messages.slice(1)]
    listedTools = [
      ...joinedFirst.tools,
      ...view.tools.filter((tool) => tool.executionId !== first.executionId),
    ]
  }
  if (listed[0]?.startsAt !== undefined) heads.push(first.turn)
  let place = first.turn
  for (const message of listed.slice(1)) {
    if (message.turn > place + 1) unread(place + 1, message.turn)
    place = Math.max(place, message.turn)
  }
  const earlier = runs.length > 0 || heads.length > 0
  const reachedStart = held.forks !== undefined && !earlier
  const handoffs = view.handoffs.filter((handoff) => handoff.kind !== "fork")
  return {
    ...view,
    messages: [...messages, ...listed],
    tools: joinedTools(tools, listedTools),
    handoffs: reachedStart
      ? [...(held.forks ?? []), ...handoffs]
      : view.earlier || earlier
        ? handoffs
        : view.handoffs,
    earlier,
    truncated: view.truncated || held.truncated,
    unread: earlier ? { runs, heads } : nothingUnread,
  }
}

export interface NextRead {
  readonly before: ConversationPoint | number
  readonly after?: number
  readonly end?: ConversationPoint
}

export function nextRead(
  shown: ViewWithEarlier,
  wanted: Iterable<number>,
): NextRead | undefined {
  const heads = new Set(shown.unread.heads)
  let best: number | undefined
  for (const place of wanted) {
    const open =
      heads.has(place) ||
      shown.unread.runs.some((run) => run.from <= place && place < run.to)
    if (open && (best === undefined || place > best)) best = place
  }
  if (best === undefined) return undefined
  const target = best
  if (heads.has(target)) {
    const message = shown.messages.find((each) => each.turn === target)
    if (!message) return undefined
    const end = startOf(message)
    return { before: end, end }
  }
  const run = shown.unread.runs.find((each) => each.from <= target && target < each.to)!
  return { before: target + 1, ...(run.from > 0 ? { after: run.from } : {}) }
}

const utf8 = new TextEncoder()
const fromUtf8 = new TextDecoder()

function headBefore(
  view: ConversationView,
  message: ConversationMessage,
  before: ConversationPoint,
): HeldTurn | undefined {
  if (!before.at) return undefined
  const from = message.startsAt ?? { part: 0, byte: 0 }
  const part = before.at.part - from.part
  const byte = before.at.byte - (part === 0 ? from.byte : 0)
  if (part < 0 || byte < 0 || part > message.parts.length) return undefined
  const parts = message.parts.slice(0, part)
  if (byte > 0) {
    const split = message.parts[part]
    const bytes = split && utf8.encode(split.text)
    if (!split || !bytes || byte > bytes.length) return undefined
    parts.push({ ...split, text: fromUtf8.decode(bytes.subarray(0, byte)) })
  }
  const toolIds = new Set(
    parts.filter((each) => each.kind === "tool").map((each) => each.toolId),
  )
  if (view.messages.length === 1 && toolIds.size > 0) return undefined
  return {
    message: { ...message, parts },
    tools: view.tools.filter(
      (tool) => tool.executionId === message.executionId && toolIds.has(tool.toolId),
    ),
  }
}
