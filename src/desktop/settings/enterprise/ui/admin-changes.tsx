import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
  type ReactNode,
} from "react"
import { codeOf } from "../adapters/enterprise-admin"
import { adminCall, idleCall, movedCode, type AdminCallState } from "../model/admin-call"
import { adminRefusalText } from "../model/admin-refusals"
import type { AdminChange, SentInvite } from "../model/enterprise-admin"
import { EnterpriseAdminContext } from "./enterprise-admin-context"

export type AdminAsker = "invite" | "invited" | "admins"

interface AdminChangesValue {
  readonly call: AdminCallState
  readonly asker: AdminAsker | undefined
  readonly version: number
  run(
    asker: AdminAsker,
    change: AdminChange,
    revision: number,
    settled?: (invite: SentInvite | undefined) => void,
  ): void
  openAgain(): void
  cancel(): void
  leave(asker: AdminAsker): void
}

const AdminChangesContext = createContext<AdminChangesValue | undefined>(undefined)

interface Flying {
  readonly asker: AdminAsker
  readonly stop: AbortController
  open?: () => void
}

export function AdminChanges({
  reread,
  children,
}: {
  reread: () => void
  children: ReactNode
}) {
  const admin = useContext(EnterpriseAdminContext)
  const [call, dispatch] = useReducer(adminCall, idleCall)
  const [asker, setAsker] = useState<AdminAsker>()
  const [version, bump] = useReducer((n: number) => n + 1, 0)
  const flying = useRef<Flying | undefined>(undefined)
  const last = useRef<AdminAsker | undefined>(undefined)
  const next = call.next
  useEffect(() => () => flying.current?.stop.abort(), [])

  const run = useCallback<AdminChangesValue["run"]>(
    (from, change, revision, settled) => {
      if (!admin || flying.current) return
      const mine: Flying = { asker: from, stop: new AbortController() }
      flying.current = mine
      last.current = from
      setAsker(from)
      dispatch({ kind: "start" })
      const changed = () => {
        bump()
        reread()
      }
      admin
        .run(change, revision, {
          signal: mine.stop.signal,
          signingIn: (open) => {
            mine.open = open
            dispatch({ kind: "signIn", version: next })
          },
          signedIn: () => dispatch({ kind: "signedIn", version: next }),
        })
        .then(
          (answer) => {
            flying.current = undefined
            dispatch({ kind: "answered", version: next })
            changed()
            settled?.(answer.invite)
          },
          (error: unknown) => {
            flying.current = undefined
            const code = codeOf(error)
            dispatch({ kind: "failed", version: next, code })
            if (code === movedCode) changed()
          },
        )
    },
    [admin, next, reread],
  )
  const leave = useCallback((from: AdminAsker) => {
    if (flying.current?.asker === from) flying.current.stop.abort()
    else if (last.current === from) dispatch({ kind: "dismiss" })
  }, [])
  const value = useMemo<AdminChangesValue>(
    () => ({
      call,
      asker,
      version,
      run,
      openAgain: () => flying.current?.open?.(),
      cancel: () => flying.current?.stop.abort(),
      leave,
    }),
    [call, asker, version, run, leave],
  )
  return (
    <AdminChangesContext.Provider value={value}>{children}</AdminChangesContext.Provider>
  )
}

export function useAdminChanges(asker: AdminAsker) {
  const changes = useContext(AdminChangesContext)
  if (!changes) throw new Error("the enterprise's changes need AdminChanges above them")
  const { leave } = changes
  useEffect(() => () => leave(asker), [asker, leave])
  return {
    version: changes.version,
    busy: changes.call.kind === "running",
    run: (
      change: AdminChange,
      revision: number,
      settled?: (invite: SentInvite | undefined) => void,
    ) => changes.run(asker, change, revision, settled),
  }
}

export function CallStatus({
  asker,
  cancels = true,
}: {
  asker: AdminAsker
  cancels?: boolean
}) {
  const changes = useContext(AdminChangesContext)
  if (changes?.asker !== asker) return null
  const { call } = changes
  if (call.kind === "running" && call.signingIn)
    return (
      <p className="teams-refusal enterprise-signing-in" role="status">
        <span>Confirm it’s you in your browser.</span>
        <button type="button" className="teams-text-button" onClick={changes.openAgain}>
          Open again
        </button>
        {cancels ? (
          <button
            type="button"
            className="teams-text-button"
            data-quiet=""
            onClick={changes.cancel}
          >
            Cancel
          </button>
        ) : null}
      </p>
    )
  if (call.kind === "unavailable")
    return (
      <p className="teams-refusal" role="status">
        This gateway can’t do that yet.
      </p>
    )
  return call.kind === "refused" ? (
    <p className="teams-refusal" role="status">
      {adminRefusalText(call.code)}
    </p>
  ) : null
}
