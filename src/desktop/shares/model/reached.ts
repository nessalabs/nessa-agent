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

/**
 * The personal gateways of other people that the window reaches through its
 * own gateway, as the window holds them
 * (`docs/state/services/desktop/workspace/teammate-reach.md`). The
 * organization's offers say which gateways have something for the person;
 * each reach says whether its gateway is live; each gateway answers, over its
 * live session, what it shares with the person. The window keeps, per
 * gateway, the newest of those answers in the reach's generation and the
 * chats it reaches, and nothing once the reach ended or its offer went.
 */

/** What a reach shows, as `guestReaches` in `@nessa/client` says it. */
export type ReachShown = "opening" | "live" | "away" | "ended"

/** A personal gateway the organization offers, by the key it is reached under. */
export interface OfferedGateway {
  readonly gatewayKey: string
  /** What its owner calls it: the offer's title. */
  readonly title: string
  /** Who offered it: the organization's principal id of its owner. */
  readonly from?: ShareSubject
  readonly through?: string
}

/** One reached gateway, as the window holds it. */
export interface ReachedGateway {
  readonly gatewayKey: string
  readonly title: string
  readonly from?: ShareSubject
  readonly through?: string
  /** Which reach of this gateway this is, counted by the window: a later one is newer. */
  readonly generation: number
  /** The route its chats were given when it was first held, kept while it is held. */
  readonly route: number
  /** Its reach has shown something other than opening at least once. */
  readonly settled?: true
  /** A read asked in this generation failed, and none has been taken since. */
  readonly unread?: true
  readonly shown: ReachShown
  readonly read?: { readonly seq: number; readonly value: SharesRead }
  /** The chats that read reaches, with the chats of the projects it shares. */
  readonly chats: readonly GuestChatEntry[]
  readonly projects: ProjectChats
}

export type Reached = ReadonlyMap<string, ReachedGateway>

export const UNTITLED_GATEWAY = "A teammate’s gateway"

/** The gateways an offers read names, each once, under the first title any of its offers gives. */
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

export function offeredStill(
  held: Reached,
  read: readonly OfferedGateway[],
  unread: readonly string[],
): readonly OfferedGateway[] {
  const named = new Set(read.map((offer) => offer.gatewayKey))
  const kept = [...held.values()].filter(
    ({ gatewayKey, through, shown }) =>
      !named.has(gatewayKey) &&
      shown !== "ended" &&
      through !== undefined &&
      unread.includes(through),
  )
  return [...read, ...kept]
}

/**
 * The gateways after an offers read: each newly offered one starts a new
 * generation, opening, holding nothing; one no longer offered is let go with
 * all the window held for it. One still offered keeps everything, its title
 * as the newest offer gives it.
 */
export function reachedOffers(
  held: Reached,
  offered: readonly OfferedGateway[],
  generation: () => number,
): Reached {
  const next = new Map<string, ReachedGateway>()
  for (const { gatewayKey, title, from, through } of offered) {
    const before = held.get(gatewayKey)
    const was =
      before && before.through !== through
        ? { ...restarted(before, generation()), through }
        : before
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

/**
 * The reaches start again over replaced clients: each gateway is opening in
 * a new generation, keeps its route and its chats (which say it is away),
 * and takes no read asked in an earlier generation.
 */
export function reachedRestarted(held: Reached, generation: () => number): Reached {
  if (held.size === 0) return held
  return new Map(
    [...held].map(([gatewayKey, was]) => [gatewayKey, restarted(was, generation())]),
  )
}

function restarted(was: ReachedGateway, generation: number): ReachedGateway {
  return { ...withoutUnread(was), generation, shown: "opening" }
}

function withoutUnread(gateway: ReachedGateway): ReachedGateway {
  const { unread: _unread, ...rest } = gateway
  return rest
}

function withoutFrom(gateway: ReachedGateway): ReachedGateway {
  const { from: _from, ...rest } = gateway
  return rest
}

/** A gateway's reach shows `shown`: one that ended holds nothing more. */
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

/** The projects a reached gateway's newest read shares, whose chats are asked of it. */
export function reachedProjects(gateway: ReachedGateway): readonly string[] {
  return gateway.read
    ? sharedProjects(gateway.read.value).map((share) => share.work.id)
    : []
}

/** A read asked in `generation` failed: the gateway is no longer still reading. */
export function reachedUnread(
  held: Reached,
  gatewayKey: string,
  generation: number,
): Reached {
  const was = held.get(gatewayKey)
  if (!was || was.generation !== generation || was.unread) return held
  return new Map(held).set(gatewayKey, { ...was, unread: true })
}

/** Whether a gateway whose shares or chats the window holds is away: held, and not live now. */
export function reachedAway(gateway: ReachedGateway): boolean {
  return (
    gateway.shown !== "live" && (gateway.read !== undefined || gateway.chats.length > 0)
  )
}

/** Work shared with the person from a gateway the window reaches, as Shared with you lists it. */
export interface ReachedWork {
  readonly gatewayKey: string
  /** The route its gateway's chats are opened under. */
  readonly route: number
  /** The gateway's name, as its offer gives it. */
  readonly title: string
  /** Who offered the gateway. */
  readonly from?: ShareSubject
  readonly away: boolean
  readonly share: Share
}

/**
 * The chats, projects and issues shared with the person on the gateways the
 * window reaches, one row each by the newest read of each gateway.
 */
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

/** Whether some reached gateway has not answered while live, or is still opening for the first time: its shares may yet come. */
export function reachedReading(reached: Reached): boolean {
  return [...reached.values()].some(
    (gateway) =>
      gateway.read === undefined &&
      !gateway.unread &&
      (gateway.shown === "live" || (gateway.shown === "opening" && !gateway.settled)),
  )
}

/** Whether a reached gateway's newest read left shares out: Show more reads further. */
export function reachedMore(reached: Reached): boolean {
  return [...reached.values()].some((gateway) => gateway.read?.value.more === true)
}
