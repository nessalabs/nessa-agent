import { Fragment, useEffect, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { DeviceFigure, type DeviceFigureKind } from "@nessa-ui/react/device-figure"
import { Dialog } from "@nessa-ui/react/dialog"
import { useNow } from "../../../clock"
import { ErrorCode, type CloudDevice } from "../../cloud"
import { ago } from "../../model/when"
import { DialogAlert } from "../../ui/dialog-alert"
import { devicesView, type NamedDevice } from "../model/devices-view"
import { useCloudDevices } from "./use-cloud-devices"
import "./cloud-devices.css"

export default function CloudDevicesDialog({
  account,
  onClose,
}: {
  account: string
  onClose: () => void
}) {
  const { heard, change, opening, signOut, retry, readAgain, dismiss } =
    useCloudDevices(account)
  const now = useNow(60_000)
  const [leaving, setLeaving] = useState<NamedDevice>()
  const view = devicesView(heard, change, leaving)
  const isGone = view.kind === "list" && leaving !== undefined
  useEffect(() => {
    if (!isGone) return
    dismiss()
    setLeaving(undefined)
  }, [isGone, dismiss])

  const isAsking = view.kind === "sign_out"
  const busy = opening || (isAsking && view.busy)
  const show = (next: NamedDevice | undefined) => {
    dismiss()
    setLeaving(next)
  }
  const tryAgain = (run: () => void) => (
    <Button disabled={busy} onClick={run}>
      Try again
    </Button>
  )
  const actions = (): ReactNode => {
    switch (view.kind) {
      case "reading":
        return null
      case "unread":
        return tryAgain(readAgain)
      case "list":
        return view.alert ? tryAgain(readAgain) : <Button onClick={onClose}>Done</Button>
      case "sign_out":
        return view.again ? (
          tryAgain(view.again === "read" ? readAgain : retry)
        ) : (
          <>
            <Button variant="tinted" disabled={busy} onClick={() => show(undefined)}>
              Back
            </Button>
            <Button
              variant="destructive"
              disabled={busy}
              onClick={() => signOut(view.device.deviceId)}
            >
              {view.busy ? "Signing out…" : "Sign out"}
            </Button>
          </>
        )
    }
  }
  return (
    <Dialog
      open
      size={isAsking ? "sm" : "md"}
      className={isAsking ? undefined : "cloud-devices-dialog"}
      title={isAsking ? `Sign ${view.device.label} out?` : "Devices on your account"}
      description={
        view.kind === "reading"
          ? "Checking with Nessa Cloud…"
          : view.kind === "unread"
            ? view.alert
            : isAsking
              ? "It leaves your account at once. What it already has stays on it."
              : undefined
      }
      data-cloud-devices={view.kind}
      onOpenChange={(open) => {
        if (!open && !busy) onClose()
      }}
      footer={<Fragment key={view.kind}>{actions()}</Fragment>}
    >
      {view.kind === "list" ? (
        <ul className="cloud-devices">
          {view.devices.map((device) => (
            <DeviceRow
              key={device.deviceId}
              device={device}
              now={now}
              onSignOut={() => show(device)}
            />
          ))}
        </ul>
      ) : null}
      {(view.kind === "list" || isAsking) && view.alert ? (
        <DialogAlert>{view.alert}</DialogAlert>
      ) : null}
      {view.kind === "reading" ? null : <ErrorCode runId={view.runId} />}
    </Dialog>
  )
}

const figures: Readonly<Record<CloudDevice["kind"], DeviceFigureKind>> = {
  computer: "monitor",
  phone: "phone",
  browser: "monitor",
}

const kinds: Readonly<Record<CloudDevice["kind"], string>> = {
  computer: "Computer",
  phone: "Phone",
  browser: "Browser",
}

function DeviceRow({
  device: { deviceId, label, kind, here, signedInAt },
  now,
  onSignOut,
}: {
  device: NamedDevice
  now: number
  onSignOut: () => void
}) {
  return (
    <li data-cloud-device={deviceId}>
      <span className="cloud-device-figure">
        <DeviceFigure kind={figures[kind]} />
      </span>
      <span className="cloud-device-name">
        {label}
        <span className="cloud-device-hint">
          {here ? "This computer" : kinds[kind]} · Signed in {ago(signedInAt, now)}
        </span>
      </span>
      {here ? null : (
        <Button
          variant="tinted"
          size="28"
          aria-label={`Sign ${label} out`}
          onClick={onSignOut}
        >
          Sign out…
        </Button>
      )}
    </li>
  )
}
