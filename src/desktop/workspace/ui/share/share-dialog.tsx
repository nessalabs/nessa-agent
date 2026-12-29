import { useNow } from "../../../../clock"
import { shallowEqual } from "react-redux"
import { Button } from "@nessa-ui/react/button"
import { Choices } from "@nessa-ui/react/choices"
import { Dialog } from "@nessa-ui/react/dialog"
import { Input } from "@nessa-ui/react/input"
import { LoadingText } from "@nessa-ui/react/loading-text"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import type { ShareDialog as ShareDialogState } from "../../application/workspace-state"
import {
  askRevoke,
  cancelRevoke,
  closeShare,
  draftShare,
  readShares,
  restartShare,
  revokeShare,
  shareSession,
} from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectSession,
  selectShareCanChange,
  selectShareHeld,
  selectShareWaitingOn,
} from "../../adapters/store/selectors"
import {
  draftFromGrant,
  emptyDraft,
  requestFrom,
  type ShareDraft,
  type ShareGrant,
  type ShareRole,
  type SharingChoices,
  type ToolPreset,
} from "../../model/sharing"
import {
  changeFailureCopy,
  choicesFailureCopy,
  deviceDetail,
  doneCopy,
  draftReasonCopy,
  driveNote,
  grantSummary,
  presetCopy,
  readFailureCopy,
  roleCopy,
  waitingCopy,
} from "./share-copy"
import { openSettings } from "../../../settings"
import { focusSessionRow } from "../row-focus"
import "./share-dialog.css"

const roles: readonly ShareRole[] = ["read", "comment", "drive"]
const presets: readonly (ToolPreset | "custom")[] = [
  "read_only_tools",
  "no_shell",
  "ask_everything",
  "all",
  "custom",
]

export default function ShareDialog({ dialog }: { dialog: ShareDialogState }) {
  const dispatch = useWorkspaceDispatch()
  const title = useWorkspaceSelector(
    (state) => selectSession(state, dialog.sessionId)?.title,
    shallowEqual,
  )
  const held = useWorkspaceSelector(selectShareHeld)
  const waiting = useWorkspaceSelector(selectShareWaitingOn)
  const changeable = useWorkspaceSelector(selectShareCanChange)
  const { draft, grants, choices } = dialog
  const outcome = requestFrom(draft, grants ?? [], choices?.limits ?? noRoom)
  const onDraft = (next: ShareDraft) => void dispatch(draftShare({ draft: next }))
  const holds = grants?.find((grant) => grant.credentialId === draft.credentialId)
  const draftReason =
    grants && choices && !held && !outcome.ok && outcome.reason !== "no-target"
      ? outcome.reason
      : null
  const submittable = (choices?.targets.length ?? 0) > 0
  const choose = (credentialId: string) => {
    const grant = grants?.find((each) => each.credentialId === credentialId)
    onDraft(grant ? draftFromGrant(grant) : emptyDraft(credentialId))
  }
  const returnFocus = (event: Event) => {
    event.preventDefault()
    const ownerDocument =
      event.currentTarget instanceof Node ? event.currentTarget.ownerDocument : document
    if (!ownerDocument) return
    const active = ownerDocument.activeElement
    if (
      active instanceof HTMLElement &&
      active !== ownerDocument.body &&
      active !== ownerDocument.documentElement
    ) {
      return
    }
    focusSessionRow(dialog.sessionId, ownerDocument)
  }
  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next) dispatch(closeShare())
      }}
      onCloseAutoFocus={returnFocus}
      size="lg"
      title={title ? `Share “${title}”` : "Share"}
      data-share-dialog=""
      data-share-state={
        grants === null ? (dialog.reading ? "reading" : "unread") : held ? "held" : "read"
      }
      footer={
        waiting || draftReason || submittable ? (
          <>
            {waiting ? (
              <p className="share-reason nessa-text-2" data-share-reason={waiting}>
                {waitingCopy[waiting]}
              </p>
            ) : draftReason && choices ? (
              <p className="share-reason nessa-text-2" data-share-reason={draftReason}>
                {draftReasonCopy(draftReason, choices.limits)}
                {draftReason === "changed" ? (
                  <>
                    {" "}
                    <Button
                      variant="tinted"
                      size="sm"
                      data-share-action="restart"
                      disabled={held}
                      onClick={() => void dispatch(restartShare())}
                    >
                      Start again
                    </Button>
                  </>
                ) : null}
              </p>
            ) : null}
            {submittable ? (
              <Button
                data-share-action="submit"
                disabled={!outcome.ok || !changeable}
                onClick={() => {
                  void dispatch(shareSession())
                }}
              >
                {holds ? "Update" : "Share"}
              </Button>
            ) : null}
          </>
        ) : null
      }
    >
      <div className="share-dialog">
        {dialog.readFailure ? (
          <div
            className="share-alert nessa-text-2"
            role="alert"
            data-share-read-failure={dialog.readFailure.part}
          >
            <p>
              {dialog.readFailure.part === "grants"
                ? readFailureCopy[dialog.readFailure.reason]
                : choicesFailureCopy[dialog.readFailure.reason]}
            </p>
            <Button
              variant="tinted"
              size="sm"
              data-share-action="retry"
              disabled={dialog.reading !== null}
              onClick={() => void dispatch(readShares())}
            >
              Try again
            </Button>
          </div>
        ) : null}
        <p
          className="share-notice nessa-text-2"
          role="status"
          data-share-notice={dialog.settled?.outcome ?? ""}
        >
          {dialog.settled
            ? dialog.settled.outcome === "done"
              ? doneCopy[dialog.settled.change.kind]
              : changeFailureCopy[dialog.settled.outcome]
            : ""}
        </p>
        {grants ? (
          <>
            <Grants
              grants={grants}
              choices={choices}
              busy={!changeable}
              onChange={choose}
              confirming={dialog.confirming?.credentialId ?? null}
              onAsk={(credentialId) => void dispatch(askRevoke({ credentialId }))}
              onCancel={() => void dispatch(cancelRevoke())}
              onRevoke={() => void dispatch(revokeShare())}
            />
            {choices ? (
              <fieldset className="share-fieldset" disabled={held} data-share-form="">
                <Form
                  choices={choices}
                  draft={draft}
                  onDraft={onDraft}
                  onChoose={choose}
                />
              </fieldset>
            ) : null}
          </>
        ) : dialog.readFailure ? null : (
          <LoadingText className="share-quiet nessa-text-2" data-share-loading="" />
        )}
      </div>
    </Dialog>
  )
}

const noRoom = { patterns: 0 }

function Grants({
  grants,
  choices,
  busy,
  onChange,
  confirming,
  onAsk,
  onCancel,
  onRevoke,
}: {
  grants: readonly ShareGrant[]
  choices: SharingChoices | null
  busy: boolean
  onChange: (credentialId: string) => void
  confirming: string | null
  onAsk: (credentialId: string) => void
  onCancel: () => void
  onRevoke: () => void
}) {
  const now = useNow(60_000)
  if (grants.length === 0) return null
  return (
    <SettingsGroup title="Shared with" data-share-grants="">
      {grants.map((grant) => {
        const target = choices?.targets.find(
          (each) => each.credentialId === grant.credentialId,
        )
        return (
          <SettingsRow
            key={grant.credentialId}
            label={
              choices === null
                ? "Device"
                : target
                  ? "Linked device"
                  : "Not a linked device"
            }
            detail={
              confirming === grant.credentialId
                ? "Revoke this device’s access to the chat?"
                : `${
                    target
                      ? deviceDetail(target.credentialId, target.issuedAt, now)
                      : `ID …${grant.credentialId.slice(-6)}`
                  } · ${grantSummary(grant)}`
            }
            data-share-grant={grant.credentialId}
            control={
              confirming === grant.credentialId ? (
                <span className="share-actions">
                  <Button
                    variant="ghost"
                    size="sm"
                    data-share-action="cancel-revoke"
                    onClick={onCancel}
                  >
                    Cancel
                  </Button>
                  <Button
                    variant="tinted"
                    size="sm"
                    className="share-revoke"
                    data-share-action="confirm-revoke"
                    disabled={busy}
                    onClick={onRevoke}
                  >
                    Revoke
                  </Button>
                </span>
              ) : (
                <span className="share-actions">
                  {target ? (
                    <Button
                      variant="ghost"
                      size="sm"
                      data-share-action="change"
                      disabled={busy}
                      onClick={() => onChange(grant.credentialId)}
                    >
                      Change
                    </Button>
                  ) : null}
                  <Button
                    variant="tinted"
                    size="sm"
                    className="share-revoke"
                    data-share-action="revoke"
                    disabled={busy}
                    onClick={() => onAsk(grant.credentialId)}
                  >
                    Revoke
                  </Button>
                </span>
              )
            }
          />
        )
      })}
    </SettingsGroup>
  )
}

function NoDevices() {
  const dispatch = useWorkspaceDispatch()
  return (
    <p className="share-empty nessa-text-2" data-share-targets="none">
      <span>No linked devices yet.</span>
      <Button
        variant="link"
        size="sm"
        className="share-link"
        data-share-action="link-device"
        onClick={() => {
          dispatch(closeShare())
          openSettings("devices", undefined, "linked-devices")
        }}
      >
        Link a device
      </Button>
    </p>
  )
}

function Form({
  choices,
  draft,
  onDraft,
  onChoose,
}: {
  choices: SharingChoices
  draft: ShareDraft
  onDraft: (draft: ShareDraft) => void
  onChoose: (credentialId: string) => void
}) {
  const now = useNow(60_000)
  if (choices.targets.length === 0) return <NoDevices />
  return (
    <section className="share-form" aria-label="Share with a device">
      <h3 className="share-heading nessa-text-2">Share with</h3>
      <Choices
        aria-label="Device"
        data-share-targets=""
        options={choices.targets.map((target) => ({
          value: target.credentialId,
          label: "Linked device",
          description: deviceDetail(target.credentialId, target.issuedAt, now),
        }))}
        value={draft.credentialId ?? ""}
        onValueChange={onChoose}
      />
      <h3 className="share-heading nessa-text-2">Role</h3>
      <SegmentedControl
        aria-label="Role"
        data-share-role=""
        value={draft.role}
        onValueChange={(value) => {
          const role = roles.find((each) => each === value)
          if (role) onDraft({ ...draft, role })
        }}
      >
        {roles.map((role) => (
          <SegmentedControlOption key={role} value={role}>
            {roleCopy[role].label}
          </SegmentedControlOption>
        ))}
      </SegmentedControl>
      <p className="share-quiet nessa-text-2">{roleCopy[draft.role].description}</p>
      {draft.role === "drive" ? <DriveFields draft={draft} onDraft={onDraft} /> : null}
    </section>
  )
}

function DriveFields({
  draft,
  onDraft,
}: {
  draft: ShareDraft
  onDraft: (draft: ShareDraft) => void
}) {
  const custom = draft.preset === "custom"
  return (
    <div className="share-drive" data-share-drive="">
      <h3 className="share-heading nessa-text-2">Tools</h3>
      <Choices
        aria-label="Tools"
        data-share-presets=""
        options={presets.map((preset) => ({
          value: preset,
          label: presetCopy[preset].label,
          description: presetCopy[preset].description,
        }))}
        value={draft.preset}
        onValueChange={(value) => {
          const preset = presets.find((each) => each === value)
          if (preset) onDraft({ ...draft, preset })
        }}
      />
      {custom ? (
        <div className="share-patterns">
          <label className="share-field nessa-text-2">
            <span>Allow</span>
            <Input
              data-share-pattern="allow"
              value={draft.allow}
              placeholder="Read, Grep, run"
              onChange={(event) => onDraft({ ...draft, allow: event.target.value })}
            />
          </label>
          <label className="share-field nessa-text-2">
            <span>Deny</span>
            <Input
              data-share-pattern="deny"
              value={draft.deny}
              placeholder="Write, Edit"
              onChange={(event) => onDraft({ ...draft, deny: event.target.value })}
            />
          </label>
          <p className="share-quiet nessa-text-2">
            Tool names, comma separated. * matches anything; deny wins.
          </p>
        </div>
      ) : null}
      <p className="share-quiet nessa-text-2" data-share-notes="">
        {driveNote}
      </p>
    </div>
  )
}
