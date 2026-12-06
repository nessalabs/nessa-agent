import { useEffect, useReducer, useRef, type ReactNode } from "react"
import { NessaRpcError, personInviteFault, personRefusal } from "@nessa/client"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Input } from "@nessa-ui/react/input"
import { DesktopIcon } from "../../ui/icons"
import { IconButton } from "../../ui/icon-button"
import {
  initialInvites,
  inviteDetail,
  inviteRoles,
  inviteToSend,
  invitesReducer,
  type InviteDraft,
  type InviteFault,
  type InviteFits,
  type InviteKeeper,
  type InviteRole,
  type InviteToSend,
  type Invited,
} from "../model/team-invites"
import { RadioList } from "./radio-list"
import { ReadFailure } from "./read-failure"
import { inviteRefusalText } from "./refusal-text"
import { useAnsweredTeamRead } from "./use-team-read"
import "./teams.css"

export type InviteSent =
  | { readonly kind: "invite"; readonly invite: InviteToSend }
  | { readonly kind: "withdraw"; readonly id: string }

const roleWords: Record<InviteRole, { name: string; detail: string }> = {
  member: { name: "Member", detail: "Works in chats and projects" },
  admin: { name: "Admin", detail: "Also invites and removes people" },
}

const keeperWords: Record<InviteKeeper, string> = {
  gateway: "They join the first time they sign in with this email.",
  provider: "They get an email with a temporary password to sign in with.",
}

const fits: InviteFits = (invite) => {
  const fault = personInviteFault({ email: invite.email, displayName: invite.name })
  return fault === "displayName" ? "name" : fault
}

function refusalCode(error: unknown): string | undefined {
  return personRefusal(error) ?? (error instanceof NessaRpcError ? error.code : undefined)
}

export function useInvites({
  read,
  send,
  now,
}: {
  read: () => Promise<Invited>
  send: (sent: InviteSent) => Promise<void>
  now: number
}): { readonly action: ReactNode; readonly section: ReactNode } {
  const [invited, , answered] = useAnsweredTeamRead(read, "invited")
  const [state, dispatch] = useReducer(invitesReducer, initialInvites)
  const sent = useRef(0)
  const add = useRef<HTMLButtonElement>(null)
  const back = useRef(false)

  useEffect(() => {
    if (state.kind !== "sending" || sent.current === state.seq) return
    sent.current = state.seq
    const seq = state.seq
    const { change } = state
    send(
      change.kind === "withdraw" ? change : { kind: "invite", invite: change.invite },
    ).then(
      () =>
        answered().then(() => {
          back.current = change.kind === "withdraw"
          dispatch({ type: "settled", seq })
        }),
      (error: unknown) =>
        answered().then(() =>
          dispatch({ type: "refused", seq, code: refusalCode(error) }),
        ),
    )
  }, [state, send, answered])

  useEffect(() => {
    if (state.kind !== "idle" || !back.current) return
    back.current = false
    const at = document.activeElement
    if (at === null || at === document.body) add.current?.focus()
  }, [state.kind])

  if (invited.kind === "reading") return { action: undefined, section: undefined }
  if (invited.kind === "failed")
    return {
      action: undefined,
      section: (
        <div className="teams-section" data-team-invites="">
          <div className="teams-section-head">
            <h3>Invited</h3>
          </div>
          <div className="teams-card">
            <ReadFailure text="Invites couldn’t be read." retry={invited.retry} />
          </div>
        </div>
      ),
    }
  const listed = invited.value
  if (!listed.managed) return { action: undefined, section: undefined }

  const sending = state.kind === "sending"
  const drafting =
    state.kind === "drafting"
      ? state
      : state.kind === "sending" && state.change.kind === "invite"
        ? { draft: state.change.draft, refusal: undefined }
        : undefined
  const refusal = state.kind === "idle" ? state.refusal : undefined
  const withdrawing =
    state.kind === "sending" && state.change.kind === "withdraw"
      ? state.change.id
      : undefined
  const waiting = listed.invites.filter((invite) => invite.id !== withdrawing)
  const stale = invited.stale
  const headed = waiting.length > 0 || refusal !== undefined || stale !== undefined

  return {
    action: (
      <IconButton
        ref={add}
        icon="add"
        label="Invite someone"
        size="sm"
        tone="muted"
        disabled={sending}
        onClick={() => dispatch({ type: "open" })}
      />
    ),
    section: (
      <div {...(headed ? { className: "teams-section" } : {})} data-team-invites="">
        {headed ? (
          <div className="teams-section-head">
            <h3>Invited</h3>
            {stale ? null : (
              <span className="teams-quiet">
                {listed.whole ? `${waiting.length} waiting` : `First ${waiting.length}`}
              </span>
            )}
          </div>
        ) : null}
        <p className="teams-refusal" role="status">
          {refusal ? inviteRefusalText(refusal) : null}
        </p>
        {waiting.length > 0 || stale ? (
          <div className="teams-card">
            {stale ? (
              <ReadFailure text="Invites couldn’t be read again." retry={stale.retry} />
            ) : null}
            {waiting.map((invite) => (
              <div key={invite.id} className="teams-item" data-invite-row={invite.id}>
                <DesktopIcon name="send" className="teams-item-icon" />
                <span className="teams-row-text">
                  <span className="teams-row-name">{invite.email}</span>
                  <span className="teams-row-detail">{inviteDetail(invite, now)}</span>
                </span>
                <span className="teams-row-side">
                  <button
                    type="button"
                    className="teams-text-button"
                    data-quiet=""
                    aria-label={`Withdraw the invite for ${invite.email}`}
                    disabled={state.kind !== "idle"}
                    onClick={() => dispatch({ type: "withdraw", id: invite.id })}
                  >
                    Withdraw
                  </button>
                </span>
              </div>
            ))}
          </div>
        ) : null}
        {drafting ? (
          <InviteDialog
            draft={drafting.draft}
            keeper={listed.keeper}
            refusal={drafting.refusal ? inviteRefusalText(drafting.refusal) : undefined}
            sending={sending}
            onDraft={(draft) => dispatch({ type: "draft", draft })}
            fault={fits(inviteToSend(drafting.draft))}
            onSend={() => dispatch({ type: "send", fits })}
            onCancel={() => dispatch({ type: "cancel" })}
          />
        ) : null}
      </div>
    ),
  }
}

function InviteDialog({
  draft,
  keeper,
  refusal,
  sending,
  fault,
  onDraft,
  onSend,
  onCancel,
}: {
  draft: InviteDraft
  fault: InviteFault | undefined
  keeper: InviteKeeper
  refusal: string | undefined
  sending: boolean
  onDraft: (draft: InviteDraft) => void
  onSend: () => void
  onCancel: () => void
}) {
  const told = fault === "name" ? "That name is too long." : refusal
  return (
    <Dialog
      open
      size="sm"
      title="Invite someone"
      className="teams-dialog teams-invite-dialog"
      onOpenChange={(open) => {
        if (!open && !sending) onCancel()
      }}
      footer={
        <>
          <Button variant="tinted" size="30" disabled={sending} onClick={onCancel}>
            Cancel
          </Button>
          <Button
            variant="inverse"
            size="30"
            disabled={sending || fault !== undefined}
            onClick={onSend}
          >
            Invite
          </Button>
        </>
      }
    >
      <form
        className="teams-profile-form"
        onSubmit={(event) => {
          event.preventDefault()
          onSend()
        }}
      >
        <Input
          className="teams-profile-name"
          type="text"
          inputMode="email"
          autoCapitalize="none"
          aria-label="Email"
          placeholder="Email"
          autoFocus
          autoComplete="off"
          spellCheck={false}
          disabled={sending}
          value={draft.email}
          onChange={(event) => onDraft({ ...draft, email: event.target.value })}
        />
        <Input
          className="teams-profile-name"
          type="text"
          aria-label="Name"
          placeholder="Name (optional)"
          autoComplete="off"
          disabled={sending}
          value={draft.name}
          onChange={(event) => onDraft({ ...draft, name: event.target.value })}
        />
        <RadioList
          label="Role"
          disabled={sending}
          items={inviteRoles.map((role) => ({
            key: role,
            checked: draft.role === role,
            onPick: () => onDraft({ ...draft, role }),
            content: (
              <span className="teams-row-text">
                <span className="teams-row-name">{roleWords[role].name}</span>
                <span className="teams-row-detail">{roleWords[role].detail}</span>
              </span>
            ),
          }))}
        />
        <p
          className="teams-invite-note"
          role="status"
          {...(told ? { "data-refusal": "" } : {})}
        >
          {told ?? keeperWords[keeper]}
        </p>
        <button type="submit" hidden />
      </form>
    </Dialog>
  )
}
