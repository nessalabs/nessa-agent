import {
  guestChats,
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
  readonly from?: string
}

/** One reached gateway, as the window holds it. */
export interface ReachedGateway {
  readonly gatewayKey: string
  readonly title: string
  readonly from?: string
  /** Which reach of this gateway this is, counted by the window: a later one is newer. */
  readonly generation: number
  readonly shown: ReachShown
  /** The newest `share.received` answer taken in this generation, and its number. */
  readonly read?: { readonly seq: number; readonly value: SharesRead }
  /** The chats that read reaches, with the chats of the projects it shares. */
  readonly chats: readonly GuestChatEntry[]
  /** Each shared project's chats, as `share.chats` answered over this reach. */
  readonly projects: ProjectChats
}

export type Reached = ReadonlyMap<string, ReachedGateway>

export const UNTITLED_GATEWAY = "A teammate’s gateway"

/** The gateways an offers read names, each once, under the first title any of its offers gives. */
export function offeredGateways(
  offers: readonly {
    readonly gatewayKey: string
    readonly title?: string
    readonly from?: string
  }[],
): readonly OfferedGateway[] {
  const named = new Map<string, { title?: string; from?: string }>()
  for (const offer of offers) {
    const title = offer.title?.trim() || undefined
    const was = named.get(offer.gatewayKey)
    named.set(offer.gatewayKey, {
      title: was?.title ?? title,
      from: was?.from ?? offer.from,
    })
  }
  return [...named].map(([gatewayKey, { title, from }]) => ({
    gatewayKey,
    title: title ?? UNTITLED_GATEWAY,
    ...(from === undefined ? {} : { from }),
  }))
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
  for (const { gatewayKey, title, from } of offered) {
    const was = held.get(gatewayKey)
    const names = { title, ...(from === undefined ? {} : { from }) }
    next.set(
      gatewayKey,
      was
        ? was.title === title && was.from === from
          ? was
          : { ...withoutFrom(was), ...names }
        : {
            gatewayKey,
            ...names,
            generation: generation(),
            shown: "opening",
            chats: [],
            projects: new Map(),
          },
    )
  }
  return next.size === held.size &&
    [...next].every(([key, each]) => held.get(key) === each)
    ? held
    : next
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
  const next: ReachedGateway =
    shown === "ended"
      ? {
          gatewayKey,
          title: was.title,
          ...(was.from === undefined ? {} : { from: was.from }),
          generation: was.generation,
          shown,
          chats: [],
          projects: new Map(),
        }
      : { ...was, shown }
  return new Map(held).set(gatewayKey, next)
}

/**
 * A `share.received` answer, numbered `seq`, asked in `generation`. Taken
 * only while that generation is held and live, and only when newer than the
 * read held; the chats move as `guestChats` says.
 */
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
  const projects = projectChatsKept(was.projects, value)
  return new Map(held).set(gatewayKey, {
    ...was,
    read: { seq, value },
    projects,
    chats: guestChats(was.chats, value, projects),
  })
}

/**
 * One shared project's `share.chats` answer (or its failure), numbered
 * `seq`, asked over the reach of `generation`: taken only while that reach is
 * held and has not ended, and as `projectChatsSettled` says against the
 * gateway's newest read; the chats move with it.
 */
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

/** Whether a gateway whose shares the window holds is away: a read held, and not live now. */
export function reachedAway(gateway: ReachedGateway): boolean {
  return gateway.shown !== "live" && gateway.read !== undefined
}

/** A chat shared with the person from a gateway the window reaches, as Shared with you lists it. */
export interface ReachedWork {
  readonly gatewayKey: string
  /** The reach it was read in. */
  readonly generation: number
  /** The gateway's name, as its offer gives it. */
  readonly title: string
  /** Who offered the gateway. */
  readonly from?: string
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
          generation: gateway.generation,
          title: gateway.title,
          ...(gateway.from === undefined ? {} : { from: gateway.from }),
          away: reachedAway(gateway),
          share,
        }))
      : [],
  )
}

/** Whether some reached gateway has not answered yet in its reach, and has not ended: its shares are still to come. */
export function reachedReading(reached: Reached): boolean {
  return [...reached.values()].some(
    (gateway) => gateway.shown !== "ended" && gateway.read === undefined,
  )
}

/** Whether a reached gateway's newest read left shares out: Show more reads further. */
export function reachedMore(reached: Reached): boolean {
  return [...reached.values()].some((gateway) => gateway.read?.value.more === true)
}
