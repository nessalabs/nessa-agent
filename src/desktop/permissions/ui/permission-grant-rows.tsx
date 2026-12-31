import { useEffect, useRef, useState } from "react"
import type { GrantStatus, Permission } from "../../../host"
import { Group, ItemRow } from "../../settings/ui/settings-controls"
import type { GrantPort } from "../model/grant-port"
import { permissionName, statusWords } from "../model/permissions"
import { usePermissionGrants } from "./permission-grants-context"

type Statuses = Readonly<Partial<Record<Permission, GrantStatus>>>

export function PermissionGrantRows() {
  const wired = usePermissionGrants()
  if (!wired || wired.offered.length === 0) return null
  return <GrantRows needed={wired.offered} grants={wired.grants} />
}

function GrantRows({
  needed,
  grants,
}: {
  needed: readonly Permission[]
  grants: GrantPort
}) {
  const [statuses, setStatuses] = useState<Statuses>({})
  const reading = useRef(0)
  useEffect(() => {
    let live = true
    const read = () => {
      const round = ++reading.current
      void Promise.all(
        needed.map(async (permission) => {
          const status = await grants
            .status(permission)
            .catch(() => "unreadable" as const)
          return [permission, status] as const
        }),
      ).then((pairs) => {
        if (live && round === reading.current) setStatuses(Object.fromEntries(pairs))
      })
    }
    read()
    let stop: (() => void) | null = null
    let lastStage: string | null = null
    void grants
      .onView((view) => {
        const stage = view?.stage ?? null
        if (stage !== lastStage && (stage === "granted" || stage === null)) read()
        lastStage = stage
      })
      .then(
        (unlisten) => (live ? (stop = unlisten) : unlisten()),
        () => {},
      )
    return () => {
      live = false
      stop?.()
    }
  }, [needed, grants])
  const shown = needed.filter((permission) => {
    const status = statuses[permission]
    return status !== undefined && status !== "not-applicable"
  })
  if (shown.length === 0) return null
  return (
    <Group title="macOS access">
      {shown.map((permission) => {
        const status = statuses[permission] ?? "unreadable"
        return (
          <ItemRow
            key={permission}
            label={permissionName(permission)}
            detail={statusWords(status)}
            data-permission={permission}
            control={
              status === "granted" ? null : (
                <button
                  type="button"
                  className="settings-button"
                  onClick={() => {
                    const round = ++reading.current
                    void grants
                      .open(permission)
                      .then(({ status }) => status)
                      .catch(() => "unreadable" as const)
                      .then((next) => {
                        if (round === reading.current)
                          setStatuses((now) => ({ ...now, [permission]: next }))
                      })
                  }}
                >
                  Allow…
                </button>
              )
            }
          />
        )
      })}
    </Group>
  )
}
