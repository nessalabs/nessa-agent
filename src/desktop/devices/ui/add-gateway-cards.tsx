import { Button } from "@nessa-ui/react/button"
import { Checkbox } from "@nessa-ui/react/checkbox"
import { Input } from "@nessa-ui/react/input"
import { KeyFingerprint } from "@nessa-ui/react/key-fingerprint"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import { useId } from "react"
import { useNow } from "../../../clock"
import { bytesToHex } from "../../settings/model/device-key"
import { ago } from "../../model/when"
import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"
import { IconButton } from "../../ui/icon-button"
import { MarkTile } from "../../ui/mark-tile"
import { copyIcon, useCopy } from "../../ui/use-copy"
import { gatewayEnrollmentCommand } from "../model/gateway-pairing"
import type {
  GatewayInvitationSelection,
  GatewayInvitationStatus,
} from "./gateway-invitation"

const phaseText: Record<GatewayInvitationStatus["phase"], string> = {
  available: "Waiting for the other gateway",
  claimed: "Check the fingerprint",
  approved: "Approved, connecting",
  staging: "Connecting",
  active: "Paired",
  terminal: "Ended",
}

function ownerText(samePerson: boolean | undefined): string {
  return samePerson === undefined
    ? "Owner unknown"
    : samePerson
      ? "Both gateways are yours"
      : "Not marked as yours"
}

function Lead({ icon }: { icon: DesktopIconRole }) {
  return (
    <MarkTile>
      <DesktopIcon name={icon} />
    </MarkTile>
  )
}

function CopyText({ text, label }: { text: string; label: string }) {
  const clipboard = useCopy(text)
  if (!clipboard) return null
  return (
    <IconButton
      icon={copyIcon(clipboard.said)}
      label={
        clipboard.said === "copied"
          ? "Copied"
          : clipboard.said === "refused"
            ? "Couldn’t copy"
            : label
      }
      onClick={clipboard.copy}
    />
  )
}

export function LinkingOff({ onTurnOn }: { onTurnOn: () => void }) {
  return (
    <SettingsGroup data-gateway-linking="off">
      <SettingsRow
        leading={<Lead icon="disconnect" />}
        label="Linking is off"
        detail="Other gateways can’t reach this Mac yet."
        control={
          <Button variant="tinted" size="28" type="button" onClick={onTurnOn}>
            Open settings
          </Button>
        }
      />
    </SettingsGroup>
  )
}

export function OwnerChoice({
  samePerson,
  token,
  busy,
  onSamePerson,
  onToken,
}: {
  samePerson: boolean
  token: string
  busy: boolean
  onSamePerson: (samePerson: boolean) => void
  onToken: (token: string) => void
}) {
  const id = useId()
  return (
    <SettingsGroup>
      <SettingsRow
        leading={<Lead icon="device" />}
        label={<label htmlFor={`${id}-same`}>Both gateways belong to me</label>}
        control={
          <Checkbox
            id={`${id}-same`}
            checked={samePerson}
            disabled={busy}
            onChange={(event) => onSamePerson(event.target.checked)}
          />
        }
      />
      {samePerson && (
        <SettingsRow
          leading={<Lead icon="access" />}
          label={<label htmlFor={`${id}-token`}>Owner access token</label>}
          detail={<span id={`${id}-kept`}>Never saved.</span>}
        >
          <Input
            id={`${id}-token`}
            type="password"
            value={token}
            autoComplete="off"
            spellCheck={false}
            disabled={busy}
            aria-describedby={`${id}-kept`}
            onChange={(event) => onToken(event.target.value)}
          />
        </SettingsRow>
      )}
    </SettingsGroup>
  )
}

export function UnfinishedInvitations({
  invitations,
  busy,
  onResume,
}: {
  invitations: readonly GatewayInvitationStatus[]
  busy: boolean
  onResume: (invitationId: number[]) => void
}) {
  const now = useNow(60_000)
  return (
    <SettingsGroup title="Unfinished">
      {invitations.map((each) => {
        const id = bytesToHex(each.invitationId)
        return (
          <SettingsRow
            key={id}
            leading={<Lead icon={each.phase === "claimed" ? "privacy" : "timer"} />}
            label={phaseText[each.phase]}
            detail={`${ownerText(each.samePerson)} · ${ago(each.createdAtMs, now)}`}
            data-gateway-pending={id}
            control={
              <Button
                variant="tinted"
                size="28"
                disabled={busy}
                aria-label={`Resume, ${phaseText[each.phase]}, ${ownerText(each.samePerson)}`}
                onClick={() => onResume(each.invitationId)}
              >
                Resume
              </Button>
            }
          />
        )
      })}
    </SettingsGroup>
  )
}

export function NewInvitation({
  samePerson,
  onChange,
}: {
  samePerson: boolean
  onChange: () => void
}) {
  return (
    <SettingsGroup>
      <SettingsRow
        leading={<Lead icon="device" />}
        label={ownerText(samePerson)}
        control={
          <Button variant="tinted" size="28" onClick={onChange}>
            Change
          </Button>
        }
      />
    </SettingsGroup>
  )
}

function headOf({ status, code, activationStopped }: GatewayInvitationSelection): {
  icon: DesktopIconRole
  label: string
  note?: string
} {
  const label = phaseText[status.phase]
  if (status.phase === "terminal")
    return {
      icon: "disconnect",
      label,
      note: status.cleanupPending ? "Cleanup is pending" : "The code no longer works",
    }
  if (activationStopped === "permanent")
    return { icon: "failed", label: "Couldn’t pair", note: "Cancel and pair again" }
  if (activationStopped === "retryable")
    return { icon: "failed", label: "Not finished", note: "Activation needs another try" }
  if (status.phase === "active")
    return { icon: "decision", label, note: "Share a chat to let it read" }
  if (status.phase === "claimed")
    return { icon: "privacy", label, note: "It must match the other gateway" }
  if (status.phase === "available" && !code)
    return { icon: "timer", label, note: "Its code was shown once; cancel for a new one" }
  return { icon: "timer", label }
}

export function SelectedInvitation({
  selection,
  port,
}: {
  selection: GatewayInvitationSelection
  port: number
}) {
  const { status, code, fingerprint, activationStopped } = selection
  const command = code && gatewayEnrollmentCommand(port, code)
  const { icon, label, note } = headOf(selection)
  const paired = status.phase === "active" && !activationStopped
  return (
    <SettingsGroup data-gateway-invitation={bytesToHex(status.invitationId)}>
      <SettingsRow
        leading={<Lead icon={icon} />}
        label={<span data-gateway-phase>{label}</span>}
        detail={
          <span role="status">
            {note && `${note} · `}
            <span data-gateway-choice>{ownerText(status.samePerson)}</span>
          </span>
        }
      >
        {fingerprint && !paired ? (
          <div data-gateway-fingerprint>
            <KeyFingerprint value={fingerprint} />
          </div>
        ) : undefined}
      </SettingsRow>
      {code && command && !status.claimedDeviceKey && (
        <>
          <SettingsRow
            leading={<Lead icon="terminal" />}
            label="Run on the other gateway"
            detail="Put this Mac’s address in place of GATEWAY_IP."
            control={<CopyText text={command} label="Copy command" />}
          >
            <pre className="devices-gateway-command">{command}</pre>
          </SettingsRow>
          <SettingsRow
            leading={<Lead icon="access" />}
            label="One-use code"
            control={
              <span className="devices-gateway-code">
                <code data-gateway-code>{code}</code>
                <CopyText text={code} label="Copy code" />
              </span>
            }
          />
        </>
      )}
    </SettingsGroup>
  )
}
