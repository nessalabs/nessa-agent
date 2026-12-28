import {
  guestChats,
  sameSubject,
  type ShareSubject,
  projectChatsKept,
  projectChatsSettled,
  receivedWork,
  sharedProjects,
  type GuestChatEntry,
  type ProjectChats,
  type ProjectChatsRead,
  type Share,
  type SharesRead,
} from "./shares"

export type ReachShown = "opening" | "live" | "away" | "ended"

export interface OfferedGateway {
  readonly gatewayKey: string
  readonly title: string
  readonly from?: ShareSubject
  readonly through?: string
}

export interface ReachedGateway {
  readonly gatewayKey: string
  readonly title: string
  readonly from?: ShareSubject
  readonly through?: string
  readonly generation: number
  readonly route: number
  readonly settled?: true
  readonly unread?: true
  readonly shown: ReachShown
  readonly read?: { readonly seq: number; readonly value: SharesRead }
  readonly chats: readonly GuestChatEntry[]
  readonly projects: ProjectChats
}

export type Reached = ReadonlyMap<string, ReachedGateway>

export const UNTITLED_GATEWAY = "A teammate’s gateway"

export function offeredGateways(
  organizationId: string,
  offers: readonly {
    readonly gatewayKey: string
    readonly title?: string
    readonly from?: string
  }[],
): readonly OfferedGateway[] {
  const named = new Map<string, { title?: string; from?: ShareSubject }>()
  for (const offer of offers) {
    const title = offer.title?.trim() || undefined
    const was = named.get(offer.gatewayKey)
    named.set(offer.gatewayKey, {
      title: was?.title ?? title,
      from:
        was?.from ??
        (offer.from === undefined
          ? undefined
          : { kind: "person", id: offer.from, organizationId }),
    })
  }
  return [...named].map(([gatewayKey, { title, from }]) => ({
    gatewayKey,
    title: title ?? UNTITLED_GATEWAY,
    ...(from === undefined ? {} : { from }),
  }))
}

export function offersToReach(
  held: Reached,
  read: readonly OfferedGateway[],
  unread: readonly string[],
): readonly OfferedGateway[] {
  const chosen = new Map<string, OfferedGateway>()
  for (const offer of read) {
    const { gatewayKey, through } = offer
    if (!chosen.has(gatewayKey) || held.get(gatewayKey)?.through === through)
      chosen.set(gatewayKey, offer)
  }
  for (const each of held.values()) {
    const { gatewayKey, through, shown } = each
    if (shown === "ended" || through === undefined || !unread.includes(through)) continue
    if (chosen.get(gatewayKey)?.through !== through) chosen.set(gatewayKey, each)
  }
  return [...chosen.values()]
}

export function reachedOffers(
  held: Reached,
  offered: readonly OfferedGateway[],
  generation: () => number,
): Reached {
  const next = new Map<string, ReachedGateway>()
  for (const { gatewayKey, title, from, through } of offered) {
    const before = held.get(gatewayKey)
    const was = before?.through === through ? before : undefined
    const names = {
      title,
      ...(from === undefined ? {} : { from }),
      ...(through === undefined ? {} : { through }),
    }
    next.set(
      gatewayKey,
      was
        ? was.title === title &&
          (was.from && from ? sameSubject(was.from, from) : was.from === from)
          ? was
          : { ...withoutFrom(was), ...names }
        : newGateway(gatewayKey, names, generation()),
    )
  }
  return next.size === held.size &&
    [...next].every(([key, each]) => held.get(key) === each)
    ? held
    : next
}

function newGateway(
  gatewayKey: string,
  names: Omit<OfferedGateway, "gatewayKey">,
  generation: number,
): ReachedGateway {
  return {
    gatewayKey,
    ...names,
    generation,
    route: generation,
    shown: "opening",
    chats: [],
    projects: new Map(),
  }
}

export function reachedRestarted(held: Reached, generation: () => number): Reached {
  if (held.size === 0) return held
  return new Map(
    [...held].map(([gatewayKey, { unread: _unread, ...was }]) => [
      gatewayKey,
      { ...was, generation: generation(), shown: "opening" as const },
    ]),
  )
}

function withoutUnread(gateway: ReachedGateway): ReachedGateway {
  const { unread: _unread, ...rest } = gateway
  return rest
}

function withoutFrom(gateway: ReachedGateway): ReachedGateway {
  const { from: _from, ...rest } = gateway
  return rest
}

export function reachedShown(
  held: Reached,
  gatewayKey: string,
  shown: ReachShown,
): Reached {
  const was = held.get(gatewayKey)
  if (!was || was.shown === shown) return held
  const settled = shown === "opening" ? {} : { settled: true as const }
  const next: ReachedGateway =
    shown === "ended"
      ? {
          gatewayKey,
          title: was.title,
          ...(was.from === undefined ? {} : { from: was.from }),
          ...(was.through === undefined ? {} : { through: was.through }),
          generation: was.generation,
          route: was.route,
          ...settled,
          shown,
          chats: [],
          projects: new Map(),
        }
      : shown === "live"
        ? { ...withoutUnread(was), ...settled, shown }
        : { ...was, ...settled, shown }
  return new Map(held).set(gatewayKey, next)
}

export function reachedAnswered(
  held: Reached,
  gatewayKey: string,
  generation: number,
  seq: number,
  value: SharesRead,
): Reached {
  const was = held.get(gatewayKey)
  if (
    !was ||
    was.generation !== generation ||
    was.shown !== "live" ||
    (was.read !== undefined && seq <= was.read.seq)
  )
    return held
  const { unread: _unread, ...rest } = was
  const projects = projectChatsKept(was.projects, value)
  return new Map(held).set(gatewayKey, {
    ...rest,
    read: { seq, value },
    projects,
    chats: guestChats(was.chats, value, projects),
  })
}

export function reachedProjectChats(
  held: Reached,
  gatewayKey: string,
  generation: number,
  channelId: string,
  settled: { readonly seq: number; readonly answer?: Omit<ProjectChatsRead, "seq"> },
): Reached {
  const was = held.get(gatewayKey)
  if (!was?.read || was.generation !== generation || was.shown === "ended") return held
  const projects = projectChatsSettled(was.projects, was.read.value, channelId, settled)
  if (projects === was.projects) return held
  return new Map(held).set(gatewayKey, {
    ...was,
    projects,
    chats: guestChats(was.chats, was.read.value, projects),
  })
}

export function reachedProjects(gateway: ReachedGateway): readonly string[] {
  return gateway.read
    ? sharedProjects(gateway.read.value).map((share) => share.work.id)
    : []
}

export function reachedUnread(
  held: Reached,
  gatewayKey: string,
  generation: number,
): Reached {
  const was = held.get(gatewayKey)
  if (!was || was.generation !== generation || was.unread) return held
  return new Map(held).set(gatewayKey, { ...was, unread: true })
}

export function reachedAway(gateway: ReachedGateway): boolean {
  return (
    gateway.shown !== "live" && (gateway.read !== undefined || gateway.chats.length > 0)
  )
}

export interface ReachedWork {
  readonly gatewayKey: string
  readonly route: number
  readonly title: string
  readonly from?: ShareSubject
  readonly away: boolean
  readonly share: Share
}

export function reachedWork(reached: Reached): readonly ReachedWork[] {
  return [...reached.values()].flatMap((gateway) =>
    gateway.read
      ? receivedWork(gateway.read.value).map((share) => ({
          gatewayKey: gateway.gatewayKey,
          route: gateway.route,
          title: gateway.title,
          ...(gateway.from === undefined ? {} : { from: gateway.from }),
          away: reachedAway(gateway),
          share,
        }))
      : [],
  )
}

export function reachedReading(reached: Reached): boolean {
  return [...reached.values()].some(
    (gateway) =>
      gateway.read === undefined &&
      !gateway.unread &&
      (gateway.shown === "live" || (gateway.shown === "opening" && !gateway.settled)),
  )
}

export function reachedMore(reached: Reached): boolean {
  return [...reached.values()].some((gateway) => gateway.read?.value.more === true)
}
