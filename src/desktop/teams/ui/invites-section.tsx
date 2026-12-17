import {
  useCallback,
  useEffect,
  useReducer,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react"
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
  type UnmanagedReason,
  type WaitingInvite,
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
  gateway: "Joins on first sign-in.",
  provider: "Sends a temporary password.",
}

const fits: InviteFits = (invite) => {
  const fault = personInviteFault({ email: invite.email, displayName: invite.name })
  return fault === "displayName" ? "name" : fault
}

function refusalCode(error: unknown): string | undefined {
  return personRefusal(error) ?? (error instanceof NessaRpcError ? error.code : undefined)
}

interface ExtraPages {
  readonly invites: readonly WaitingInvite[]
  readonly next?: string
  readonly whole?: boolean
  readonly loading: boolean
  readonly failed: boolean
}

const initialExtra: ExtraPages = {
  invites: [],
  loading: false,
  failed: false,
}

export interface InvitesController {
  readonly action: ReactNode
  readonly section: ReactNode
  readonly dialog: ReactNode
  readonly inviteActionRef: RefObject<HTMLButtonElement | null>
  readonly status: "reading" | "failed" | "unmanaged" | "managed"
  readonly reason?: UnmanagedReason
  readonly keeper?: InviteKeeper
  readonly invites: readonly WaitingInvite[]
  readonly whole: boolean
  readonly hasMore: boolean
  readonly loadingMore: boolean
  readonly loadMoreFailed: boolean
  readonly loadMore: () => void
  readonly sending: boolean
  readonly idle: boolean
  readonly refusal?: string
  readonly retry?: () => void
  readonly stale?: { readonly retry: () => void }
  readonly now: number
  readonly openInvite: (email?: string) => void
  readonly withdraw: (id: string) => void
}

export function useInvites({
  read,
  send,
  now,
  enabled = true,
}: {
  read: (after?: string) => Promise<Invited>
  send: (sent: InviteSent) => Promise<void>
  now: number
  enabled?: boolean
}): InvitesController {
  const readFirst = useCallback(
    () => (enabled ? read(undefined) : Promise.resolve<Invited>({ managed: false })),
    [enabled, read],
  )
  const [invited, , answered] = useAnsweredTeamRead(
    readFirst,
    enabled ? "invited" : "invited:off",
  )
  const [state, dispatch] = useReducer(invitesReducer, initialInvites)
  const [extra, setExtra] = useState<ExtraPages>(initialExtra)
  const sent = useRef(0)
  const add = useRef<HTMLButtonElement>(null)
  const back = useRef(false)
  const pageEpoch = useRef(0)
  const loadingMoreRef = useRef(false)
  const idleRef = useRef(true)
  idleRef.current = state.kind === "idle"

  const resetPages = useCallback(() => {
    pageEpoch.current += 1
    loadingMoreRef.current = false
    setExtra(initialExtra)
  }, [])

  useEffect(() => {
    resetPages()
    return () => {
      pageEpoch.current += 1
      loadingMoreRef.current = false
    }
  }, [enabled, read, resetPages])

  useEffect(() => {
    if (state.kind !== "sending" || sent.current === state.seq) return
    sent.current = state.seq
    const seq = state.seq
    const { change } = state
    resetPages()
    send(
      change.kind === "withdraw" ? change : { kind: "invite", invite: change.invite },
    ).then(
      () =>
        answered().then(() => {
          resetPages()
          back.current = change.kind === "withdraw"
          dispatch({ type: "settled", seq })
        }),
      (error: unknown) =>
        answered().then(() => {
          resetPages()
          dispatch({ type: "refused", seq, code: refusalCode(error) })
        }),
    )
  }, [state, send, answered, resetPages])

  useEffect(() => {
    if (state.kind !== "idle" || !back.current) return
    back.current = false
    const at = document.activeElement
    if (at === null || at === document.body) add.current?.focus()
  }, [state.kind])

  const openInvite = useCallback((email?: string) => {
    dispatch(email ? { type: "open", email } : { type: "open" })
  }, [])

  const withdraw = useCallback((id: string) => {
    dispatch({ type: "withdraw", id })
  }, [])

  const baseNext =
    enabled &&
    invited.kind === "read" &&
    !invited.stale &&
    invited.value.managed &&
    !invited.value.whole
      ? invited.value.next
      : undefined
  const activeNext = extra.whole === undefined ? baseNext : extra.next

  const loadMore = useCallback(() => {
    if (
      !enabled ||
      !idleRef.current ||
      loadingMoreRef.current ||
      activeNext === undefined
    )
      return
    loadingMoreRef.current = true
    const epoch = pageEpoch.current
    setExtra((prev) => ({ ...prev, loading: true, failed: false }))
    void read(activeNext).then(
      (page) => {
        if (pageEpoch.current !== epoch) return
        loadingMoreRef.current = false
        if (!page.managed) {
          resetPages()
          void answered()
          return
        }
        setExtra((prev) => {
          const seen = new Set(prev.invites.map((each) => each.id))
          const merged = [
            ...prev.invites,
            ...page.invites.filter((each) => !seen.has(each.id)),
          ]
          return {
            invites: merged,
            ...(page.whole || page.next === undefined ? {} : { next: page.next }),
            whole: page.whole,
            loading: false,
            failed: false,
          }
        })
      },
      () => {
        if (pageEpoch.current !== epoch) return
        loadingMoreRef.current = false
        setExtra((prev) => ({ ...prev, loading: false, failed: true }))
      },
    )
  }, [activeNext, answered, enabled, read, resetPages])

  if (!enabled || invited.kind === "reading")
    return {
      action: undefined,
      section: undefined,
      dialog: undefined,
      inviteActionRef: add,
      status: "reading",
      invites: [],
      whole: true,
      hasMore: false,
      loadingMore: false,
      loadMoreFailed: false,
      loadMore,
      sending: false,
      idle: true,
      now,
      openInvite,
      withdraw,
    }
  if (invited.kind === "failed") {
    const retry = () => {
      resetPages()
      invited.retry()
    }
    return {
      action: undefined,
      section: (
        <div className="teams-section" data-team-invites="">
          <div className="teams-section-head">
            <h3>Invited</h3>
          </div>
          <div className="teams-card">
            <ReadFailure text="Invites couldn’t be read." retry={retry} />
          </div>
        </div>
      ),
      dialog: undefined,
      inviteActionRef: add,
      status: "failed",
      invites: [],
      whole: true,
      hasMore: false,
      loadingMore: false,
      loadMoreFailed: false,
      loadMore,
      sending: false,
      idle: true,
      retry,
      now,
      openInvite,
      withdraw,
    }
  }
  const listed = invited.value
  if (!listed.managed)
    return {
      action: undefined,
      section: undefined,
      dialog: undefined,
      inviteActionRef: add,
      status: "unmanaged",
      ...(listed.reason ? { reason: listed.reason } : {}),
      invites: [],
      whole: true,
      hasMore: false,
      loadingMore: false,
      loadMoreFailed: false,
      loadMore,
      sending: false,
      idle: true,
      now,
      openInvite,
      withdraw,
    }

  const sending = state.kind === "sending"
  const idle = state.kind === "idle"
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
  const seen = new Set(listed.invites.map((each) => each.id))
  const combined = [
    ...listed.invites,
    ...extra.invites.filter((each) => !seen.has(each.id)),
  ]
  const waiting = combined.filter((invite) => invite.id !== withdrawing)
  const whole = extra.whole ?? listed.whole
  const hasMore = activeNext !== undefined
  const stale = invited.stale
    ? {
        retry: () => {
          resetPages()
          invited.stale?.retry()
        },
      }
    : undefined
  const refusalText = refusal ? inviteRefusalText(refusal) : undefined
  const headed =
    waiting.length > 0 || refusalText !== undefined || stale !== undefined || extra.failed

  const dialog = drafting ? (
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
  ) : null

  const controller: InvitesController = {
    action: (
      <IconButton
        ref={add}
        icon="add"
        label="Invite someone"
        size="sm"
        tone="muted"
        disabled={sending}
        onClick={() => openInvite()}
      />
    ),
    section: null,
    dialog,
    inviteActionRef: add,
    status: "managed",
    keeper: listed.keeper,
    invites: waiting,
    whole,
    hasMore,
    loadingMore: extra.loading,
    loadMoreFailed: extra.failed,
    loadMore,
    sending,
    idle,
    ...(refusalText ? { refusal: refusalText } : {}),
    ...(stale ? { stale } : {}),
    now,
    openInvite,
    withdraw,
  }

  return {
    ...controller,
    section: (
      <div {...(headed ? { className: "teams-section" } : {})} data-team-invites="">
        {headed ? (
          <div className="teams-section-head">
            <h3>Invited</h3>
            {stale ? null : (
              <span className="teams-quiet">
                {whole ? `${waiting.length} waiting` : `First ${waiting.length}`}
              </span>
            )}
          </div>
        ) : null}
        <p className="teams-refusal" role="status">
          {refusalText ?? null}
        </p>
        {waiting.length > 0 || stale || extra.failed ? (
          <InvitesList invites={controller} />
        ) : null}
        {dialog}
      </div>
    ),
  }
}

export function InvitesList({
  invites,
  query,
  empty,
}: {
  invites: InvitesController
  query?: string
  empty?: string
}) {
  const needle = query?.trim().toLowerCase() ?? ""
  const visible = needle
    ? invites.invites.filter(
        (invite) =>
          invite.email.toLowerCase().includes(needle) ||
          (invite.name?.toLowerCase().includes(needle) ?? false),
      )
    : invites.invites

  const emptyMessage = needle
    ? !invites.whole || invites.hasMore
      ? `No match in the first ${invites.invites.length} invites.`
      : "No matching invites."
    : (empty ?? "No pending invites.")

  return (
    <div className="teams-card">
      {invites.stale ? (
        <ReadFailure text="Invites couldn’t be read again." retry={invites.stale.retry} />
      ) : null}
      {visible.length === 0 && !invites.stale ? (
        <p className="teams-empty">{emptyMessage}</p>
      ) : (
        visible.map((invite) => (
          <div key={invite.id} className="teams-item" data-invite-row={invite.id}>
            <DesktopIcon name="send" className="teams-item-icon" />
            <span className="teams-row-text">
              <span className="teams-row-name">{invite.email}</span>
              <span className="teams-row-detail">
                {inviteDetail(invite, invites.now)}
              </span>
            </span>
            <span className="teams-row-side">
              <button
                type="button"
                className="teams-text-button"
                data-quiet=""
                aria-label={`Withdraw the invite for ${invite.email}`}
                disabled={!invites.idle}
                onClick={() => invites.withdraw(invite.id)}
              >
                Withdraw
              </button>
            </span>
          </div>
        ))
      )}
      {invites.loadMoreFailed ? (
        <ReadFailure text="More invites couldn’t be read." retry={invites.loadMore} />
      ) : invites.hasMore ? (
        <button
          type="button"
          className="teams-more"
          disabled={!invites.idle || invites.loadingMore}
          onClick={invites.loadMore}
        >
          {invites.loadingMore ? "Loading…" : "Load more"}
        </button>
      ) : null}
    </div>
  )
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
      size="md"
      title="Invite someone"
      className="teams-dialog teams-invite-dialog"
      onOpenChange={(open) => {
        if (!open && !sending) onCancel()
      }}
      footer={
        <>
          <Button
            variant="tinted"
            size="30"
            shape="pill"
            disabled={sending}
            onClick={onCancel}
          >
            Cancel
          </Button>
          <Button
            variant="inverse"
            size="30"
            shape="pill"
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
