import { useId, useLayoutEffect, useRef, type ReactNode } from "react"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import { RowAction } from "../../settings/ui/settings-controls"
import { asksByWeight, type AskLine } from "../model/ask-words"
import { type GatewayAsk } from "../model/setup-sheet"
import { AskRow, CriticalAsks } from "./ask-cards"
import { useAppPermissions } from "./use-app-permissions"
import "./app-permissions.css"

export function AppPermissions({
  appId,
  digest,
  name,
  heading,
}: {
  appId: string
  digest: string
  name: string
  heading: (count?: number) => ReactNode
}) {
  const { reader, held, read, change, signInAgain } = useAppPermissions({ appId, digest })
  const { reading, waiting, changing, failed, signIn } = reader
  const why = useId()
  const shown = useRef<HTMLDivElement>(null)
  const asked = useRef(false)
  useLayoutEffect(() => {
    if (reading.kind !== "read" || !asked.current) return
    asked.current = false
    shown.current?.focus()
  }, [reading.kind])
  const signing = useRef(false)
  useLayoutEffect(() => {
    if (signIn !== undefined || !signing.current) return
    signing.current = false
    shown.current?.focus()
  }, [signIn])
  const trySignIn = () => {
    if (signIn?.kind !== "failed") return
    signing.current = true
    void signInAgain()
  }
  const tryAgain = () => {
    if (waiting) return
    asked.current = true
    read()
  }
  const drawn = (count: number | undefined, state: string, content: ReactNode) => (
    <>
      {heading(count)}
      <div
        ref={shown}
        tabIndex={-1}
        className="app-permissions"
        data-app-permissions={state}
      >
        {content}
      </div>
    </>
  )
  if (reading.kind !== "read")
    return drawn(
      undefined,
      reading.kind,
      <SettingsGroup>
        <SettingsRow
          label="Permissions"
          detail={
            <span id={why}>
              {waiting || reading.kind === "reading" ? "Loading" : "Couldn’t read these"}
            </span>
          }
          disabled={reading.kind === "reading"}
          pending={reading.kind === "unread" && waiting}
          control={
            reading.kind === "unread" ? (
              <RowAction
                aria-describedby={why}
                onClick={tryAgain}
                aria-disabled={waiting}
              >
                Try again
              </RowAction>
            ) : undefined
          }
        />
      </SettingsGroup>,
    )
  if (reading.requested.length === 0)
    return drawn(
      0,
      "none",
      <p className="app-permissions-note">{`${name} asks for nothing in Nessa.`}</p>,
    )
  const { critical, normal } = asksByWeight(reading.requested)
  const row = (line: AskLine<GatewayAsk>) => (
    <AskRow
      key={line.name}
      line={line}
      on={!reading.off.includes(line.name)}
      pending={changing?.name === line.name}
      waits={held || changing !== undefined}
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
  return drawn(
    reading.requested.length,
    "read",
    <>
      <p className="app-permissions-note">
        {`Changing a permission signs ${name} out and stops the chats it is running.`}
      </p>
      {signIn === undefined || signIn.kind === "replacing" ? null : (
        <div role="alert">
          <SettingsGroup>
            <SettingsRow
              label={`${name} couldn’t sign in again`}
              detail={
                <span id={why}>
                  {signIn.kind === "retrying"
                    ? "Signing in…"
                    : "Its program on this computer may be signed out or stopped"}
                </span>
              }
              control={
                <RowAction
                  aria-describedby={why}
                  onClick={trySignIn}
                  aria-disabled={signIn.kind === "retrying"}
                >
                  Try again
                </RowAction>
              }
              pending={signIn.kind === "retrying"}
              data-app-sign-in={signIn.kind}
            />
          </SettingsGroup>
        </div>
      )}
      <CriticalAsks lines={critical}>{row}</CriticalAsks>
      {normal.length > 0 ? (
        <SettingsGroup title="It can">{normal.map(row)}</SettingsGroup>
      ) : null}
    </>,
  )
}
