import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react"
import { useFeature } from "../../app-mode"
import type { OrgLinkPorts } from "../application/link-mac"
import type { OfferKeeper } from "../application/offer-keeper"
import type { MacLinkStatus } from "../model/mac-link"

export interface OrgLink {
  readonly ports: OrgLinkPorts
  readonly keeper: OfferKeeper
}

export interface MacLinkStatusState {
  readonly status: MacLinkStatus | undefined
  readonly link: MacLinkStatus["link"]
  readonly reread: () => void
}

const OrgLinkContext = createContext<OrgLink | undefined>(undefined)

const emptyMacLinkStatus: MacLinkStatusState = {
  status: undefined,
  link: undefined,
  reread: () => {},
}

const MacLinkStatusContext = createContext<MacLinkStatusState>(emptyMacLinkStatus)

/** How often the window keeps its Mac's offers when nothing asked sooner. */
const KEEP_EVERY_MS = 30_000

/**
 * The window's one offer keeper and Mac link-status reader (made with the
 * window's dependencies, so a share change anywhere asks it too), run while
 * teams are on: when the window opens, when it is focused, when the
 * organizations it is signed in to change, after the person links or unlinks,
 * and every half minute (shares change from other windows and clients too).
 */
export function OrgLinkProvider({
  orgLink: given,
  children,
}: {
  orgLink: OrgLink | undefined
  children: ReactNode
}) {
  const orgLink = useFeature("teams") ? given : undefined
  const [status, setStatus] = useState<MacLinkStatus | undefined>(undefined)
  const seqRef = useRef(0)
  const mountedRef = useRef(true)

  useEffect(() => {
    mountedRef.current = true
    return () => {
      mountedRef.current = false
      seqRef.current += 1
    }
  }, [])

  const reread = useCallback(() => {
    if (!orgLink) {
      seqRef.current += 1
      setStatus(undefined)
      return
    }
    const seq = ++seqRef.current
    void orgLink.ports
      .mac()
      .then((mac) => mac.org.linkStatus())
      .then(
        (next) => {
          if (mountedRef.current && seqRef.current === seq) {
            setStatus(next)
          }
        },
        () => {
          // Leave prior status unchanged on transient read failure.
        },
      )
  }, [orgLink])

  useEffect(() => {
    if (!orgLink) {
      seqRef.current += 1
      setStatus(undefined)
      return
    }
    const ask = () => orgLink.keeper.ask()
    ask()
    reread()
    const timer = window.setInterval(ask, KEEP_EVERY_MS)
    window.addEventListener("focus", ask)
    const stopHearing = orgLink.ports.onOrganizations(() => {
      ask()
      reread()
    })
    return () => {
      seqRef.current += 1
      window.clearInterval(timer)
      window.removeEventListener("focus", ask)
      stopHearing()
    }
  }, [orgLink, reread])

  const linkStatus = useMemo<MacLinkStatusState>(
    () => ({
      status,
      link: status?.link,
      reread,
    }),
    [status, reread],
  )

  return (
    <OrgLinkContext.Provider value={orgLink}>
      <MacLinkStatusContext.Provider value={linkStatus}>
        {children}
      </MacLinkStatusContext.Provider>
    </OrgLinkContext.Provider>
  )
}

export function useOrgLink(): OrgLink | undefined {
  return useContext(OrgLinkContext)
}

export function useMacLinkStatus(): MacLinkStatusState {
  return useContext(MacLinkStatusContext)
}
