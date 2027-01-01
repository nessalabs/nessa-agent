import type {
  SessionEarlier,
  SessionMessage,
  SessionPoint,
  SessionTool,
  SessionView,
} from "@nessa/client/internal"

type Handoff = SessionView["handoffs"][number]

export interface HeldTurn {
  readonly message: SessionMessage
  readonly tools: readonly SessionTool[]
  readonly end?: SessionPoint
}

export interface EarlierTurns {
  readonly turns: ReadonlyMap<number, HeldTurn>
  readonly forks?: readonly Handoff[]
  readonly truncated: boolean
  readonly skipped?: ReadonlySet<number>
}

export interface Unread {
  readonly runs: readonly { readonly from: number; readonly to: number }[]
  readonly heads: readonly number[]
  readonly headStarts?: Readonly<Record<number, string>>
}

export type ViewWithEarlier = SessionView & { readonly unread: Unread }

export const noTurns: EarlierTurns = { turns: new Map(), truncated: false }
export const nothingUnread: Unread = { runs: [], heads: [] }

export function startOf(message: SessionMessage): SessionPoint {
  return message.startsAt === undefined
    ? { turnId: message.turnId }
    : { turnId: message.turnId, at: message.startsAt }
}

const placeOf = (point: SessionPoint) =>
  point.at === undefined ? -1 : point.at.part * 2 ** 32 + point.at.byte

export function samePoint(a: SessionPoint, b: SessionPoint): boolean {
  return a.turnId === b.turnId && a.at?.part === b.at?.part && a.at?.byte === b.at?.byte
}

export function joined(
  older: readonly SessionMessage[],
  newer: readonly SessionMessage[],
): SessionMessage[] {
  const last = older.at(-1)
  const first = newer[0]
  if (!last || !first || last.turnId !== first.turnId) return [...older, ...newer]
  if (first.startsAt === undefined) return [...older.slice(0, -1), ...newer]
  const parts = [...last.parts]
  let rest = first.parts
  const split = parts.at(-1)
  if (first.startsAt.byte > 0 && split && rest[0]) {
    parts[parts.length - 1] = { ...split, text: split.text + rest[0].text }
    rest = rest.slice(1)
  }
  const { startsAt: _cut, ...current } = first
  const whole: SessionMessage = {
    ...current,
    parts: [...parts, ...rest],
    userText: last.userText,
    attachments: last.attachments,
    files: last.files,
    ...(last.uploads === undefined ? {} : { uploads: last.uploads }),
    ...(last.personWords === undefined ? {} : { personWords: last.personWords }),
    ...(last.answered === undefined ? {} : { answered: last.answered }),
    ...(last.mcpApp === undefined ? {} : { mcpApp: last.mcpApp }),
    ...(last.startsAt === undefined ? {} : { startsAt: last.startsAt }),
  }
  return [...older.slice(0, -1), whole, ...newer.slice(1)]
}

const toolKey = (tool: SessionTool) => JSON.stringify([tool.turnId, tool.toolId])

export function joinedTools(
  older: readonly SessionTool[],
  newer: readonly SessionTool[],
): SessionTool[] {
  const current = new Set(newer.map(toolKey))
  return [...older.filter((tool) => !current.has(toolKey(tool))), ...newer]
}

function toolsByTurn(tools: readonly SessionTool[]): Map<string, SessionTool[]> {
  const calls = new Map<string, SessionTool[]>()
  for (const tool of tools) {
    const list = calls.get(tool.turnId) ?? []
    list.push(tool)
    calls.set(tool.turnId, list)
  }
  return calls
}

const finished = (message: SessionMessage) =>
  message.status !== "running" && message.status !== "queued"

export function withPage(
  held: EarlierTurns,
  page: SessionEarlier,
  view: SessionView,
  end?: SessionPoint,
  place?: number,
): EarlierTurns | undefined {
  const turns = new Map(held.turns)
  const calls = toolsByTurn(page.tools)
  const first = view.messages[0]
  for (const message of page.messages) {
    const read: HeldTurn = { message, tools: calls.get(message.turnId) ?? [] }
    const was = turns.get(message.turn)
    if (was && was.message.turnId !== message.turnId) return undefined
    const listed = view.messages.find((each) => each.turn === message.turn)
    if (listed && listed.turnId !== message.turnId) return undefined
    const isHead =
      end !== undefined && end.at !== undefined && message.turnId === end.turnId
    if (isHead) {
      const known = was?.message ?? (listed === first ? listed : undefined)
      if (!known || !samePoint(end, startOf(known))) continue
      const head = admitted(view, was ? joinedTurn(read, was) : read, true)
      if (head) turns.set(message.turn, head)
      continue
    }
    const kept = admitted(view, read, true)
    if (!kept) {
      turns.delete(message.turn)
      continue
    }
    if (
      !was ||
      startsEarlier(kept.message, was.message) ||
      (kept.message.startsAt === undefined && !sameHeld(was, kept))
    )
      turns.set(message.turn, kept)
  }
  takeChangedViews(view, turns)
  const missed =
    page.truncated &&
    place !== undefined &&
    !page.messages.some((message) => message.turn === place)
  const skipped =
    missed && !held.skipped?.has(place)
      ? new Set([...(held.skipped ?? []), place])
      : held.skipped
  const oldest = page.messages[0]
  const reachedStart =
    !page.more &&
    (oldest === undefined
      ? place === 0 && !page.truncated
      : oldest.turn === 0 && oldest.startsAt === undefined)
  const sameForks =
    held.forks !== undefined &&
    JSON.stringify(held.forks) === JSON.stringify(page.handoffs)
  const forks = reachedStart && !sameForks ? page.handoffs : held.forks
  return {
    turns,
    ...(forks ? { forks } : {}),
    truncated: held.truncated || page.truncated,
    ...(skipped ? { skipped } : {}),
  }
}

const OUTPUT_CUT = "[Output truncated]"

function cutRows(view: SessionView, tools: readonly SessionTool[]): boolean {
  if (view.messages.length === 1 && tools.length > 0) return true
  return tools.some(
    (tool) =>
      tool.changesCut === true || tool.stepsCut === true || tool.details === OUTPUT_CUT,
  )
}

function startsEarlier(a: SessionMessage, b: SessionMessage): boolean {
  if (b.startsAt === undefined) return false
  if (a.startsAt === undefined) return true
  return placeOf(startOf(a)) < placeOf(startOf(b))
}

function sameEnd(a: SessionPoint | undefined, b: SessionPoint | undefined): boolean {
  if (a === b) return true
  return a !== undefined && b !== undefined && samePoint(a, b)
}

function keepsHead(view: SessionView, turn: HeldTurn): boolean {
  const first = view.messages[0]
  return (
    first !== undefined &&
    first.turn === turn.message.turn &&
    first.startsAt !== undefined &&
    first.turnId === turn.message.turnId &&
    first.status === turn.message.status &&
    turn.end !== undefined &&
    samePoint(turn.end, startOf(first))
  )
}

function joinedTurn(head: HeldTurn, rest: HeldTurn): HeldTurn {
  const [message] = joined([head.message], [rest.message])
  return {
    message: message ?? rest.message,
    tools: joinedTools(head.tools, rest.tools),
    ...(rest.end ? { end: rest.end } : {}),
  }
}

function takeChangedViews(view: SessionView, turns: Map<number, HeldTurn>): void {
  if (!view.changedViews && !view.timerClocks) return
  const changed = new Map(view.changedViews?.map((each) => [each.viewId, each]))
  const clocks = new Map(view.timerClocks?.map((each) => [each.viewId, each.clock]))
  for (const [place, turn] of turns) {
    if (
      !turn.message.views?.some(({ viewId }) => changed.has(viewId) || clocks.has(viewId))
    )
      continue
    const views = turn.message.views.map((held) => {
      const now = changed.get(held.viewId) ?? held
      const clock = now.timer && clocks.get(held.viewId)
      return clock ? { ...now, clock } : now
    })
    const now = { ...turn, message: { ...turn.message, views } }
    if (!sameHeld(turn, now)) turns.set(place, now)
  }
}

function admitted(view: SessionView, turn: HeldTurn, read = false): HeldTurn | undefined {
  const listed = view.messages.find((each) => each.turn === turn.message.turn)
  if (!listed) return turn.end === undefined && finished(turn.message) ? turn : undefined
  if (listed !== view.messages[0] || listed.startsAt === undefined) return undefined
  if (listed.turnId !== turn.message.turnId) return undefined
  if (listed.status !== turn.message.status) return undefined
  if (!read && turn.end !== undefined) return keepsHead(view, turn) ? turn : undefined
  if (!startsEarlier(turn.message, listed)) return undefined
  return headBefore(turn, startOf(listed), read)
}

export function absorbed(
  held: EarlierTurns,
  previous: SessionView | undefined,
  view: SessionView,
): EarlierTurns {
  const turns = new Map(held.turns)
  const places = new Set(view.messages.map((message) => message.turn))
  for (const [place, turn] of held.turns) {
    if (turn.end !== undefined) places.add(place)
  }
  const forks =
    held.forks ??
    (previous && !previous.earlier && !previous.truncated
      ? previous.handoffs.filter((handoff) => handoff.kind === "fork")
      : undefined)
  if (previous) {
    const tools = toolsByTurn(previous.tools)
    const first = previous.messages[0]
    for (const message of previous.messages) {
      const existing = held.turns.get(message.turn)
      if (existing && keepsHead(view, existing)) continue
      places.add(message.turn)
      const shown: HeldTurn = { message, tools: tools.get(message.turnId) ?? [] }
      if (previous.truncated || cutRows(previous, shown.tools)) {
        turns.delete(message.turn)
        continue
      }
      const head = message === first ? existing : undefined
      turns.set(
        message.turn,
        head && keepsHead(previous, head) ? joinedTurn(head, shown) : shown,
      )
    }
  }
  for (const place of places) {
    const turn = turns.get(place)
    if (!turn) continue
    const kept = admitted(view, turn)
    const was = held.turns.get(place)
    if (!kept) turns.delete(place)
    else turns.set(place, was && sameHeld(was, kept) ? was : kept)
  }
  takeChangedViews(view, turns)
  if (forks === held.forks && sameTurns(turns, held.turns)) return held
  return {
    turns,
    truncated: held.truncated,
    ...(forks ? { forks } : {}),
    ...(held.skipped ? { skipped: held.skipped } : {}),
  }
}

function sameHeld(a: HeldTurn, b: HeldTurn): boolean {
  const x = a.message
  const y = b.message
  return (
    sameEnd(a.end, b.end) &&
    x.turnId === y.turnId &&
    x.status === y.status &&
    x.userText === y.userText &&
    JSON.stringify(x.plan) === JSON.stringify(y.plan) &&
    JSON.stringify(x.views) === JSON.stringify(y.views) &&
    x.startsAt?.part === y.startsAt?.part &&
    x.startsAt?.byte === y.startsAt?.byte &&
    x.parts.length === y.parts.length &&
    x.parts.every((part, at) => {
      const other = y.parts[at]
      return (
        other !== undefined &&
        part.kind === other.kind &&
        part.text === other.text &&
        part.toolId === other.toolId
      )
    }) &&
    a.tools.length === b.tools.length &&
    a.tools.every((tool, at) => {
      const other = b.tools[at]
      return tool === other || JSON.stringify(tool) === JSON.stringify(other)
    })
  )
}

export function sameEarlier(a: EarlierTurns, b: EarlierTurns): boolean {
  return (
    a.forks === b.forks &&
    a.truncated === b.truncated &&
    a.skipped === b.skipped &&
    sameTurns(a.turns, b.turns)
  )
}

function sameTurns(
  a: ReadonlyMap<number, HeldTurn>,
  b: ReadonlyMap<number, HeldTurn>,
): boolean {
  if (a.size !== b.size) return false
  for (const [place, turn] of a) {
    const other = b.get(place)
    if (
      !other ||
      !sameEnd(other.end, turn.end) ||
      other.message !== turn.message ||
      other.tools.length !== turn.tools.length ||
      other.tools.some((tool, index) => tool !== turn.tools[index])
    )
      return false
  }
  return true
}

export function withEarlier(view: SessionView, held: EarlierTurns): ViewWithEarlier {
  const first = view.messages[0]
  if (!first) return { ...view, unread: nothingUnread }
  const listedPlaces = new Set(view.messages.map((message) => message.turn))
  const tools = toolsByTurn(view.tools)
  const viewTools = (executionId: string) => tools.get(executionId) ?? []
  const entries: { place: number; turn: HeldTurn }[] = []
  for (const [place, turn] of held.turns)
    if (!listedPlaces.has(place) && turn.end === undefined) entries.push({ place, turn })
  for (const message of view.messages) {
    const listedTurn: HeldTurn = { message, tools: viewTools(message.turnId) }
    const head = message === first ? held.turns.get(message.turn) : undefined
    const turn = head && keepsHead(view, head) ? joinedTurn(head, listedTurn) : listedTurn
    entries.push({ place: message.turn, turn })
  }
  entries.sort((a, b) => a.place - b.place)
  const runs: { from: number; to: number }[] = []
  const heads: number[] = []
  const headStarts: Record<number, string> = {}
  const skipped = held.skipped
  const unreadOne = (from: number, to: number) => {
    if (to <= from) return
    const last = runs.at(-1)
    if (last && last.to === from) last.to = to
    else runs.push({ from, to })
  }
  const unread = (from: number, to: number) => {
    if (!skipped) return unreadOne(from, to)
    let start = from
    for (const place of [...skipped]
      .filter((each) => from <= each && each < to)
      .sort((a, b) => a - b)) {
      unreadOne(start, place)
      start = place + 1
    }
    unreadOne(start, to)
  }
  const messages: SessionMessage[] = []
  const heldTools: SessionTool[] = []
  let next = 0
  for (const { place, turn } of entries) {
    unread(next, place)
    if (turn.message.startsAt !== undefined && !skipped?.has(place)) {
      heads.push(place)
      headStarts[place] = `${turn.message.startsAt.part}:${turn.message.startsAt.byte}`
    }
    messages.push(turn.message)
    heldTools.push(...turn.tools)
    next = Math.max(next, place + 1)
  }
  const oldest = entries[0]
  if (
    view.earlier &&
    held.forks === undefined &&
    runs.length === 0 &&
    heads.length === 0 &&
    oldest?.place === 0 &&
    oldest.turn.message.startsAt === undefined &&
    !skipped?.has(0)
  )
    heads.push(0)
  const earlier = runs.length > 0 || heads.length > 0
  const reachedStart = held.forks !== undefined && !earlier
  const handoffs = view.handoffs.filter((handoff) => handoff.kind !== "fork")
  return {
    ...view,
    messages,
    tools: joinedTools(heldTools, view.tools),
    handoffs: reachedStart
      ? [...(held.forks ?? []), ...handoffs]
      : view.earlier || earlier
        ? handoffs
        : view.handoffs,
    earlier,
    truncated: view.truncated || held.truncated,
    unread: earlier
      ? {
          runs,
          heads,
          ...(Object.keys(headStarts).length > 0 ? { headStarts } : {}),
        }
      : nothingUnread,
  }
}

export interface NextRead {
  readonly place: number
  readonly before: SessionPoint | number
  readonly after?: number
  readonly end?: SessionPoint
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
    if (message.startsAt === undefined) return { place: target, before: startOf(message) }
    const end = startOf(message)
    return { place: target, before: end, end }
  }
  const run = shown.unread.runs.find((each) => each.from <= target && target < each.to)
  if (!run) return undefined
  return {
    place: target,
    before: target + 1,
    ...(run.from > 0 ? { after: run.from } : {}),
  }
}

function sameReadTarget(a: NextRead, b: NextRead): boolean {
  if (a.place !== b.place) return false
  if (typeof a.before === "number" || typeof b.before === "number")
    return a.before === b.before
  return samePoint(a.before, b.before)
}

export function readAdvanced(after: ViewWithEarlier, read: NextRead): boolean {
  const still = nextRead(after, [read.place])
  return still === undefined || !sameReadTarget(still, read)
}

const utf8 = new TextEncoder()
const fromUtf8 = new TextDecoder()

function headBefore(
  turn: HeldTurn,
  before: SessionPoint,
  read: boolean,
): HeldTurn | undefined {
  const message = turn.message
  if (!before.at) return undefined
  const from = message.startsAt ?? { part: 0, byte: 0 }
  const part = before.at.part - from.part
  const byte = before.at.byte - (part === 0 ? from.byte : 0)
  if (part < 0 || byte < 0 || part > message.parts.length) return undefined
  if (part === message.parts.length && byte === 0 && !read && !finished(message))
    return undefined
  const parts = message.parts.slice(0, part)
  if (byte > 0) {
    const split = message.parts[part]
    const bytes = split && utf8.encode(split.text)
    if (!split || !bytes || byte > bytes.length) return undefined
    parts.push({ ...split, text: fromUtf8.decode(bytes.subarray(0, byte)) })
  }
  if (parts.length === 0 && message.startsAt !== undefined) return undefined
  const toolIds = new Set(
    parts.filter((each) => each.kind === "tool").map((each) => each.toolId),
  )
  return {
    message: { ...message, parts },
    tools: turn.tools.filter((tool) => toolIds.has(tool.toolId)),
    end: before,
  }
}
