import { useEffect, useRef } from "react"
import type { Permission } from "../../../host"
import type { GrantPort } from "../model/grant-port"
import { usePermissionGrants } from "./permission-grants-context"

function allowing(
  grants: GrantPort,
  permission: Permission,
  mayAsk: () => Promise<boolean>,
  onDone: (allowed: boolean | undefined) => void,
): () => void {
  let live = true
  let guided = false
  let stop = () => {}
  const close = () => void grants.close().catch(() => {})
  const done = (allowed: boolean | undefined) => {
    if (!live) return
    live = false
    stop()
    onDone(allowed)
  }
  const ask = async () => {
    if (!(await mayAsk())) return done(undefined)
    if (!live) return
    const status = await grants.open(permission)
    if (status === "granted") return done(true)
    if (status !== "not-granted") return done(undefined)
    const unlisten = await grants.onView((view) => {
      guided = view?.permission === permission
      if (guided || !live) return
      void grants.status(permission).then(
        (now) => done(now === "granted"),
        () => done(undefined),
      )
    })
    if (live) {
      stop = unlisten
      return
    }
    unlisten()
    if (guided) close()
  }
  void ask().catch(() => done(undefined))
  return () => {
    if (!live) return
    live = false
    stop()
    if (guided) close()
  }
}

export function AllowAccess({
  permission,
  mayAsk,
  onDone,
}: {
  permission: Permission
  mayAsk: () => Promise<boolean>
  onDone: (allowed: boolean | undefined) => void
}) {
  const grants = usePermissionGrants()?.grants
  const told = useRef({ mayAsk, onDone })
  told.current = { mayAsk, onDone }
  useEffect(() => {
    if (!grants) return told.current.onDone(undefined)
    return allowing(
      grants,
      permission,
      () => told.current.mayAsk(),
      (allowed) => told.current.onDone(allowed),
    )
  }, [grants, permission])
  return null
}
