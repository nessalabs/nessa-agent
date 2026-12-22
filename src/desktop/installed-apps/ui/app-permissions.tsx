import { useLayoutEffect, useRef } from "react"
import { SettingsGroup } from "@nessa-ui/react/settings-group"
import { ItemRow, RowAction } from "../../settings/ui/settings-controls"
import { asksByWeight, type AskLine, type GatewayAsk } from "../model/setup-sheet"
import { AskRow, CriticalAsks } from "./ask-cards"
import { useAppPermissions } from "./use-app-permissions"
import "./app-permissions.css"

export function AppPermissions({
  appId,
  digest,
  name,
}: {
  appId: string
  digest: string
  name: string
}) {
  const { reader, read, change } = useAppPermissions({ appId, digest })
  const { reading, waiting, changing, failed } = reader
  const shown = useRef<HTMLDivElement>(null)
  const asked = useRef(false)
  useLayoutEffect(() => {
    if (reading.kind !== "read" || !asked.current) return
    asked.current = false
    shown.current?.focus()
  }, [reading.kind])
  const tryAgain = () => {
    if (waiting) return
    asked.current = true
    read()
  }
  if (reading.kind !== "read")
    return (
      <SettingsGroup data-app-permissions={reading.kind}>
        <ItemRow
          label="Permissions"
          detail={waiting ? "Loading" : "Couldn’t read these"}
          unavailable={reading.kind === "reading"}
          control={
            reading.kind === "unread" ? (
              <RowAction onClick={tryAgain}>Try again</RowAction>
            ) : undefined
          }
        />
      </SettingsGroup>
    )
  if (reading.requested.length === 0)
    return (
      <div
        ref={shown}
        tabIndex={-1}
        className="app-permissions"
        data-app-permissions="none"
      >
        <p className="app-permissions-note">{`${name} asks for nothing in Nessa.`}</p>
      </div>
    )
  const { critical, normal } = asksByWeight(reading.requested)
  const row = (line: AskLine<GatewayAsk>) => (
    <AskRow
      key={line.name}
      line={line}
      on={!reading.off.includes(line.name)}
      pending={changing?.name === line.name}
      waits={changing !== undefined}
      onTurn={(on) => void change(line.name, on)}
      data-app-permission={line.name}
    >
      {failed?.name === line.name ? (
        <p className="app-permissions-failed" role="alert">
          {failed.words}
        </p>
      ) : undefined}
    </AskRow>
  )
  return (
    <div
      ref={shown}
      tabIndex={-1}
      className="app-permissions"
      data-app-permissions="read"
    >
      <p className="app-permissions-note">
        {`Changing one signs ${name} out and stops the chats it is running.`}
      </p>
      <CriticalAsks lines={critical}>{row}</CriticalAsks>
      {normal.length > 0 ? (
        <SettingsGroup title="It can">{normal.map(row)}</SettingsGroup>
      ) : null}
    </div>
  )
}
