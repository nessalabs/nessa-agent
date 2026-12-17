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
import { useVisibilityPoll } from "../../../clock"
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
        () => {},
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
    const stopHearing = orgLink.ports.onOrganizations(() => {
      ask()
      reread()
    })
    return () => {
      seqRef.current += 1
      stopHearing()
    }
  }, [orgLink, reread])

  useVisibilityPoll({
    enabled: Boolean(orgLink),
    intervalMs: KEEP_EVERY_MS,
    onPoll: () => orgLink?.keeper.ask(),
    refreshOnFocus: true,
    refreshOnVisible: true,
  })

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
