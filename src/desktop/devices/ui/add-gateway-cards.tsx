import { Button } from "@nessa-ui/react/button"
import { Checkbox } from "@nessa-ui/react/checkbox"
import { Input } from "@nessa-ui/react/input"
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
            leading={<Lead icon="timer" />}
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

export function NewInvitation({ samePerson }: { samePerson: boolean }) {
  return (
    <SettingsGroup>
      <SettingsRow
        leading={<Lead icon="device" />}
        label="New invitation"
        detail={ownerText(samePerson)}
      />
    </SettingsGroup>
  )
}

function noteOf({
  status,
  code,
  activationStopped,
}: GatewayInvitationSelection): string | undefined {
  if (status.cleanupPending) return "Cleanup is pending. Resume to finish."
  if (activationStopped === "permanent")
    return "Activation can’t finish. Cancel and pair again."
  if (activationStopped === "retryable") return "Activation needs another try."
  if (status.phase === "active") return "It can read a chat once you share it."
  if (status.phase === "terminal") return "The code no longer works."
  if (status.phase === "available" && !code)
    return "The code is shown once. Cancel to get a new one."
  return undefined
}

export function SelectedInvitation({
  selection,
  port,
}: {
  selection: GatewayInvitationSelection
  port: number
}) {
  const { status, code, fingerprint } = selection
  const command = code && gatewayEnrollmentCommand(port, code)
  const note = noteOf(selection)
  return (
    <SettingsGroup data-gateway-invitation={bytesToHex(status.invitationId)}>
      <SettingsRow
        leading={
          <Lead
            icon={
              status.phase === "active"
                ? "decision"
                : status.phase === "terminal"
                  ? "disconnect"
                  : "timer"
            }
          />
        }
        label={<span data-gateway-phase>{phaseText[status.phase]}</span>}
        detail={<span data-gateway-choice>{ownerText(status.samePerson)}</span>}
      >
        {note && (
          <p className="devices-muted" role="status">
            {note}
          </p>
        )}
      </SettingsRow>
      {code && command && (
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
      {fingerprint && (
        <SettingsRow
          leading={<Lead icon="privacy" />}
          label="Does this match the other gateway?"
        >
          <code className="devices-gateway-command" data-gateway-fingerprint>
            {fingerprint}
          </code>
        </SettingsRow>
      )}
    </SettingsGroup>
  )
}
