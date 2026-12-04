import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useState,
  type ReactNode,
} from "react"
import { useFeature } from "../../app-mode"
import { useTeamRead, type Shown } from "../../teams"
import { RECEIVED_PAGES, type SharesGateway } from "../adapters/shares-gateway"
import type { Candidates, SharesRead } from "../model/shares"

const SharesContext = createContext<SharesGateway | undefined>(undefined)

/** How often the window asks again what is shared with the person. */
const RECEIVED_EVERY_MS = 30_000

interface Received {
  readonly read: Shown<SharesRead>
  readonly reread: () => void
  /** Reads further: more pages of what is shared, from then on. */
  readonly showMore: () => void
}

const ReceivedContext = createContext<Received>({
  read: { kind: "reading" },
  reread: () => {},
  showMore: () => {},
})

interface CandidatesRead {
  readonly read: Shown<Candidates>
  readonly reread: () => void
}

const CandidatesContext = createContext<CandidatesRead>({
  read: { kind: "reading" },
  reread: () => {},
})

/**
 * The window's sharing: the gateway for every share read and change, and
 * what is shared with the person, read when the window opens, when it is
 * focused, after the person changes a share, and every half minute (the
 * gateway sends no notice of a new share). Reads are numbered; an older
 * answer never replaces a newer one (`teams/model/team-reads.ts`).
 */
export function SharesProvider({
  gateway: given,
  children,
}: {
  gateway: SharesGateway | undefined
  children: ReactNode
}) {
  // Sharing is part of teams, which shows in Advanced (Settings › Workspace).
  const gateway = useFeature("teams") ? given : undefined
  const [pages, setPages] = useState(RECEIVED_PAGES)
  const showMore = useCallback(() => setPages((count) => count + RECEIVED_PAGES), [])
  const [read, reread] = useTeamRead(
    gateway ? () => gateway.received(pages) : undefined,
    `received ${pages}`,
  )
  const [candidates, rereadCandidates] = useTeamRead(
    gateway ? () => gateway.candidates() : undefined,
    "candidates",
  )
  useEffect(() => {
    if (!gateway) return
    const timer = window.setInterval(reread, RECEIVED_EVERY_MS)
    window.addEventListener("focus", reread)
    return () => {
      window.clearInterval(timer)
      window.removeEventListener("focus", reread)
    }
  }, [gateway, reread])
  return (
    <SharesContext.Provider value={gateway}>
      <ReceivedContext.Provider value={{ read, reread, showMore }}>
        <CandidatesContext.Provider
          value={{ read: candidates, reread: rereadCandidates }}
        >
          {children}
        </CandidatesContext.Provider>
      </ReceivedContext.Provider>
    </SharesContext.Provider>
  )
}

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
