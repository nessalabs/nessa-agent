import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import { useFeature } from "../../app-mode"
import type { Shown } from "../../teams"
import { useTeamRead } from "../../teams/ui/use-team-read"
import { type SharedChatSummary, type SharesGateway } from "../adapters/shares-gateway"
import { reachedGatewayId, type ReachedGateways } from "../application/reached-gateways"
import { reachedAway, type Reached, type ReachedGateway } from "../model/reached"
import { LOCAL_GATEWAY_ID } from "../../workspace/model/gateway-id"
import {
  RECEIVED_PAGES,
  guestChats,
  knownSubjectName,
  projectChatsKept,
  projectChatsSettled,
  sharedProjects,
  type Candidates,
  type GuestChatEntry,
  type ProjectChats,
  type ProjectChatsEntry,
  type SharesRead,
} from "../model/shares"

const SharesContext = createContext<SharesGateway | undefined>(undefined)

/** How often the window asks again what is shared with the person. */
const RECEIVED_EVERY_MS = 30_000

interface Received {
  readonly read: Shown<SharesRead>
  readonly reread: () => void
  /** Reads further: more pages of what is shared, from then on. */
  readonly showMore: () => void
  /** How many reads the window has asked for so far. */
  readonly asked: () => number
  /** Which read, counted as `asked` counts, answered `value`. */
  readonly askedAt: (value: SharesRead) => number
}

const ReceivedContext = createContext<Received>({
  read: { kind: "reading" },
  reread: () => {},
  showMore: () => {},
  asked: () => 0,
  askedAt: () => 0,
})

interface CandidatesRead {
  readonly read: Shown<Candidates>
  readonly reread: () => void
}

const ProjectChatsContext = createContext<ProjectChats<SharedChatSummary>>(new Map())

const nothingReached: Reached = new Map()
interface ReachedNow {
  readonly reached: Reached
  readonly asked: () => number
  readonly reread: () => void
}
const ReachedContext = createContext<ReachedNow>({
  reached: nothingReached,
  asked: () => 0,
  reread: () => {},
})

const CandidatesContext = createContext<CandidatesRead>({
  read: { kind: "reading" },
  reread: () => {},
})

/**
 * The window's sharing: the gateway for every share read and change, and
 * what is shared with the person, read when the window opens, when it is
 * focused, after the person changes a share, and every half minute (the
 * gateway sends no notice of a new share). Reads are numbered; an older
 * answer never replaces a newer one (`teams/model/team-reads.ts`). Each
 * newer read asks `share.chats` for every project it shares, numbered the
 * same way (`projectChatsAnswered`), and hands the chats the shares reach to
 * the window's conversations as guest chats (`guestChats`); a refused step
 * in one reads again. Other people's own gateways that offer the person
 * something (`reached`) are read on the same occasions.
 */
export function SharesProvider({
  gateway: given,
  reached: givenReached,
  children,
}: {
  gateway: SharesGateway | undefined
  reached?: ReachedGateways<unknown>
  children: ReactNode
}) {
  const teams = useFeature("teams")
  const gateway = teams ? given : undefined
  const reached = teams ? givenReached : undefined
  const reachedNow = useSyncExternalStore(
    useCallback(
      (listener: () => void) => reached?.subscribe(listener) ?? noop,
      [reached],
    ),
    () => reached?.reached() ?? nothingReached,
  )
  const [pages, setPages] = useState(RECEIVED_PAGES)
  const showMore = useCallback(() => setPages((count) => count + RECEIVED_PAGES), [])
  const count = useRef({ asked: 0, at: new WeakMap<SharesRead, number>() })
  const asked = useCallback(() => count.current.asked, [])
  const askedAt = useCallback((value: SharesRead) => count.current.at.get(value) ?? 0, [])
  const [read, reread] = useTeamRead(
    gateway
      ? async () => {
          count.current.asked += 1
          const seq = count.current.asked
          const value = await gateway.received(pages)
          count.current.at.set(value, seq)
          return value
        }
      : undefined,
    `received ${pages}`,
  )
  const [candidates, rereadCandidates] = useTeamRead(
    gateway ? () => gateway.candidates() : undefined,
    "candidates",
  )
  const guests = useRef<readonly GuestChatEntry<SharedChatSummary>[]>([])
  const value = read.kind === "read" ? read.value : undefined
  const [projects, setProjects] = useState<ProjectChats<SharedChatSummary>>(
    () => new Map(),
  )
  const chatsAsked = useRef(0)
  const newest = useRef<SharesRead | undefined>(undefined)
  useEffect(() => {
    if (!gateway || !value) return
    newest.current = value
    const shared = new Set(sharedProjects(value).map((share) => share.work.id))
    setProjects((held) => projectChatsKept(held, value))
    const settle = (
      channelId: string,
      settled: Parameters<typeof projectChatsSettled<SharedChatSummary>>[3],
    ) =>
      setProjects((held) =>
        projectChatsSettled(held, newest.current ?? value, channelId, settled),
      )
    for (const channelId of shared) {
      chatsAsked.current += 1
      const seq = chatsAsked.current
      gateway.chats(channelId).then(
        ({ rows, complete }) => settle(channelId, { seq, answer: { rows, complete } }),
        () => settle(channelId, { seq }),
      )
    }
  }, [gateway, value])
  const known = candidates.kind === "read" ? candidates.value : undefined
  useEffect(() => {
    if (!gateway || !value) return
    guests.current = guestChats(guests.current, value, projects)
    gateway.guests(
      guests.current.map((chat) => {
        const ownerName = chat.owner ? knownSubjectName(chat.owner, known) : undefined
        return ownerName === undefined ? chat : { ...chat, ownerName }
      }),
    )
  }, [gateway, value, projects, known])
  useEffect(() => {
    reached?.setCandidates?.(known)
  }, [reached, known])
  useEffect(() => gateway?.onGuestRefused(() => reread()), [gateway, reread])
  const shown = <T,>(value: Shown<T>): Shown<T> => (gateway ? value : { kind: "reading" })
  useEffect(() => {
    if (!gateway) return
    reread()
    rereadCandidates()
    const timer = window.setInterval(reread, RECEIVED_EVERY_MS)
    window.addEventListener("focus", reread)
    return () => {
      window.clearInterval(timer)
      window.removeEventListener("focus", reread)
    }
  }, [gateway, reread, rereadCandidates])
  useEffect(() => {
    if (!reached) return
    return () => void reached.stop()
  }, [reached])
  const rereadReached = useCallback(() => reached?.read(pages), [reached, pages])
  const reachedValue = useMemo<ReachedNow>(
    () => ({
      reached: reachedNow,
      asked: () => reached?.asked() ?? 0,
      reread: rereadReached,
    }),
    [reachedNow, reached, rereadReached],
  )
  useEffect(() => {
    if (!reached) return
    const read = rereadReached
    read()
    const timer = window.setInterval(read, RECEIVED_EVERY_MS)
    window.addEventListener("focus", read)
    const offOrganizations = reached.onOrganizations(read)
    return () => {
      window.clearInterval(timer)
      window.removeEventListener("focus", read)
      offOrganizations()
    }
  }, [reached, rereadReached])
  return (
    <SharesContext.Provider value={gateway}>
      <ReceivedContext.Provider
        value={{ read: shown(read), reread, showMore, asked, askedAt }}
      >
        <CandidatesContext.Provider
          value={{ read: shown(candidates), reread: rereadCandidates }}
        >
          <ProjectChatsContext.Provider value={projects}>
            <ReachedContext.Provider value={reachedValue}>
              {children}
            </ReachedContext.Provider>
          </ProjectChatsContext.Provider>
        </CandidatesContext.Provider>
      </ReceivedContext.Provider>
    </SharesContext.Provider>
  )
}

/** Other people's own gateways the window reaches, and what each last said it shares with the person. */
export function useReachedShares(): Reached {
  return useContext(ReachedContext).reached
}

/**
 * One gateway's shares as a view of work shared from it reads them: the
 * window's own gateway (`gatewayId` absent or local) or a gateway it
 * reaches. Every view of shared work reads only its own gateway's place, so
 * one gateway's read never ends or opens work listed by another.
 */
export interface SharedPlace {
  readonly gatewayId: string
  /** The gateway's name, for a gateway other than the window's own. */
  readonly title?: string
  /** The person in the window's organization who offered the gateway, for one other than the window's own. */
  readonly from?: ReachedGateway["from"]
  /** Whether the gateway is away now while the window holds what it shared. */
  readonly away: boolean
  /**
   * Whether the window no longer holds the gateway on the route the id
   * names: signed out, its offer withdrawn, or its reach ended. Work opened
   * from it has ended.
   */
  readonly gone: boolean
  readonly read: Shown<SharesRead>
  readonly reread: () => void
  /** How many reads the window has asked so far, counted as `askedAt` counts. */
  readonly asked: () => number
  /** Which read answered `value`, counted as `asked` counts. */
  readonly askedAt: (value: SharesRead) => number
  /** One shared project's chats, as `share.chats` on this gateway answered it. */
  readonly projectChats: (channelId: string) => ProjectChatsEntry<SharedChatSummary>
}

export function useSharedPlace(gatewayId: string | undefined): SharedPlace {
  const own = useContext(ReceivedContext)
  const ownProjects = useContext(ProjectChatsContext)
  const reachedNow = useContext(ReachedContext)
  return useMemo<SharedPlace>(() => {
    if (gatewayId === undefined || gatewayId === LOCAL_GATEWAY_ID)
      return {
        gatewayId: LOCAL_GATEWAY_ID,
        away: false,
        gone: false,
        read: own.read,
        reread: own.reread,
        asked: own.asked,
        askedAt: own.askedAt,
        projectChats: (channelId) => ownProjects.get(channelId) ?? {},
      }
    const gateway = [...reachedNow.reached.values()].find(
      (each) => reachedGatewayId(each.gatewayKey, each.route) === gatewayId,
    )
    const held = gateway?.read
    return {
      gatewayId,
      ...(gateway ? { title: gateway.title } : {}),
      ...(gateway?.from === undefined ? {} : { from: gateway.from }),
      away: gateway ? reachedAway(gateway) : false,
      gone: !gateway || gateway.shown === "ended",
      read: held ? { kind: "read", value: held.value } : { kind: "reading" },
      reread: reachedNow.reread,
      asked: reachedNow.asked,
      askedAt: (value) => (held?.value === value ? held.seq : 0),
      projectChats: (channelId) =>
        (gateway?.projects.get(channelId) as
          ProjectChatsEntry<SharedChatSummary> | undefined) ?? {},
    }
  }, [gatewayId, own, ownProjects, reachedNow])
}

function noop() {}

export function useSharesGateway(): SharesGateway | undefined {
  return useContext(SharesContext)
}

/** What is shared with the person, as last read, and a way to read it again. */
export function useReceivedShares(): Received {
  return useContext(ReceivedContext)
}

/** The organization's people and teams, as last read. */
export function useShareCandidates(): Shown<Candidates> {
  return useContext(CandidatesContext).read
}

/**
 * The organization's people and teams, read again when the calling view
 * opens: people and teams change while the window is open, and a picker
 * offers who is there now.
 */
export function useFreshShareCandidates(): Shown<Candidates> {
  const { read, reread } = useContext(CandidatesContext)
  useEffect(() => {
    reread()
  }, [reread])
  return read
}

/** The shares on one piece of work, read again on `reread`. */
export function useWorkShares(
  gateway: SharesGateway | undefined,
  kind: "channel" | "conversation" | "issue",
  id: string,
): readonly [Shown<SharesRead>, () => void] {
  const load = useCallback(
    () =>
      gateway ? gateway.list({ kind, id }) : Promise.reject(new Error("no gateway")),
    [gateway, kind, id],
  )
  return useTeamRead(gateway ? load : undefined, `${kind}:${id}`)
}
