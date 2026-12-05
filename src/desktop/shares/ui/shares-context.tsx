import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react"
import { useFeature } from "../../app-mode"
import { useTeamRead, type Shown } from "../../teams"
import { type SharedChatSummary, type SharesGateway } from "../adapters/shares-gateway"
import type { ReachedGateways } from "../application/reached-gateways"
import type { Reached } from "../model/reached"
import {
  RECEIVED_PAGES,
  guestChats,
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
const ReachedContext = createContext<Reached>(nothingReached)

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
  useEffect(() => {
    if (!gateway || !value) return
    guests.current = guestChats(guests.current, value, projects)
    gateway.guests(guests.current)
  }, [gateway, value, projects])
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
  useEffect(() => {
    if (!reached) return
    const read = () => reached.read(pages)
    read()
    const timer = window.setInterval(read, RECEIVED_EVERY_MS)
    window.addEventListener("focus", read)
    const offOrganizations = reached.onOrganizations(read)
    return () => {
      window.clearInterval(timer)
      window.removeEventListener("focus", read)
      offOrganizations()
    }
  }, [reached, pages])
  return (
    <SharesContext.Provider value={gateway}>
      <ReceivedContext.Provider
        value={{ read: shown(read), reread, showMore, asked, askedAt }}
      >
        <CandidatesContext.Provider
          value={{ read: shown(candidates), reread: rereadCandidates }}
        >
          <ProjectChatsContext.Provider value={projects}>
            <ReachedContext.Provider value={reachedNow}>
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
  return useContext(ReachedContext)
}

function noop() {}

export function useSharesGateway(): SharesGateway | undefined {
  return useContext(SharesContext)
}

/** What is shared with the person, as last read, and a way to read it again. */
export function useReceivedShares(): Received {
  return useContext(ReceivedContext)
}

/** A shared project's chats as the window holds them: the newest list, and whether the newest read failed. */
export function useSharedProjectChats(
  channelId: string,
): ProjectChatsEntry<SharedChatSummary> {
  return useContext(ProjectChatsContext).get(channelId) ?? {}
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
