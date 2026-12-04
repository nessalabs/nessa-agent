import { useCallback, useState, type ReactNode } from "react"
import { SharePeopleProvider, type ShareableWork } from "../../workspace"
import { LazyShareDialog } from "./lazy-shares"
import { useSharesGateway } from "./shares-context"

/**
 * Holds the Share… dialog a chat's or an issue's menu opens, so it outlives
 * the menu, and gives the workspace the way to open it while sharing is on.
 */
export function ShareHost({ children }: { children: ReactNode }) {
  const gateway = useSharesGateway()
  const [open, setOpen] = useState<ShareableWork | null>(null)
  const openSharing = useCallback((work: ShareableWork) => setOpen(work), [])
  return (
    <SharePeopleProvider open={gateway ? openSharing : null}>
      {children}
      {gateway && open ? (
        <LazyShareDialog
          key={`${open.kind}:${open.id}`}
          gateway={gateway}
          work={{ kind: open.kind, id: open.id }}
          workName={open.name}
          listShares
          onDone={() => setOpen(null)}
        />
      ) : null}
    </SharePeopleProvider>
  )
}
