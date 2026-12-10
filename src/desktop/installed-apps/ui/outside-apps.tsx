import { Input } from "@nessa-ui/react/input"
import { useEffect, useReducer, useRef, useState } from "react"
import { useClipboardWrite } from "../../../conversation"
import { Choice, Group, ItemRow, RowAction } from "../../settings/ui/settings-controls"
import type { OutsideKeysGateway } from "../adapters/outside-keys-gateway"
import {
  closedDialog,
  keyDialog,
  type OutsideKey,
  type OutsideScope,
} from "../model/outside-keys"

/**
 * Settings › Apps › Outside apps: keys for programs that run outside Nessa.
 *
 * ```text
 * Make a key… ── naming (name, what it may do) ── Make ── credential.issue
 *     {requestId kept for a retry} ──▶ showing the secret once, with Copy
 *     an answer for a dialog closed since ──▶ dropped; the list shows the key
 * Revoke ── credential.revoke ──▶ a program signed in with it is refused at
 *     its next request
 * ```
 */
const SCOPES: readonly { id: OutsideScope; label: string }[] = [
  { id: "health", label: "Check Nessa is running" },
  { id: "chats", label: "Start and read its own chats" },
]

const SCOPE_WORDS: Record<OutsideKey["scope"], string> = {
  health: "Checks Nessa is running",
  chats: "Starts and reads its own chats",
  other: "Made elsewhere",
}

type Listing =
  | { readonly kind: "reading" }
  | { readonly kind: "unread" }
  | { readonly kind: "ready"; readonly keys: readonly OutsideKey[] }

export function OutsideApps({
  gateway,
  requestId,
}: {
  gateway: OutsideKeysGateway | undefined
  requestId: () => string
}) {
  const [listing, setListing] = useState<Listing>({ kind: "reading" })
  const [reads, setReads] = useState(0)
  const [dialog, send] = useReducer(keyDialog, closedDialog)
  const [revoking, setRevoking] = useState<string>()
  const [problem, setProblem] = useState<string>()
  const [copied, setCopied] = useState(false)
  const writeClipboard = useClipboardWrite()
  const listed = useRef(0)

  useEffect(() => {
    if (!gateway) return
    const current = ++listed.current
    gateway.list().then(
      (keys) => {
        if (current === listed.current) setListing({ kind: "ready", keys })
      },
      () => {
        if (current === listed.current) setListing({ kind: "unread" })
      },
    )
  }, [gateway, reads])

  const reread = () => setReads((count) => count + 1)

  const make = () => {
    if (!gateway || dialog.phase !== "naming") return
    const fresh = requestId()
    const next = keyDialog(dialog, { type: "make", requestId: fresh })
    if (next.phase !== "issuing") return
    send({ type: "make", requestId: fresh })
    const { version, requestId: id, name, scope } = next
    gateway.make(name, scope, id).then(
      (made) => {
        send({ type: "issued", version, requestId: id, secret: made.secret })
        reread()
      },
      (error: unknown) => {
        send({ type: "refused", version, requestId: id, words: words(error) })
        reread()
      },
    )
  }

  const revoke = (key: OutsideKey) => {
    if (!gateway || revoking) return
    setRevoking(key.credentialId)
    setProblem(undefined)
    gateway
      .revoke(key.credentialId, requestId())
      .catch((error: unknown) =>
        setProblem(`Couldn’t revoke ${key.name}: ${words(error)}`),
      )
      .finally(() => {
        setRevoking(undefined)
        reread()
      })
  }

  const keys = listing.kind === "ready" ? listing.keys : []
  const status = !gateway
    ? "Connect a gateway"
    : listing.kind === "reading"
      ? "Loading…"
      : listing.kind === "unread"
        ? "Couldn’t read your keys."
        : "No keys yet"

  return (
    <Group
      title="Outside apps"
      note="A key lets a program outside Nessa sign in to this gateway, only for what you chose."
    >
      {keys.length === 0 && (
        <ItemRow
          label={status}
          unavailable={listing.kind !== "ready"}
          control={
            listing.kind === "unread" ? (
              <RowAction onClick={reread}>Try again</RowAction>
            ) : undefined
          }
        />
      )}
      {keys.map((key) => (
        <ItemRow
          key={key.credentialId}
          label={key.name || "Unnamed key"}
          detail={`${SCOPE_WORDS[key.scope]} · made ${made(key.issuedAt)}`}
          data-outside-key={key.credentialId}
          control={
            <RowAction
              icon="delete"
              disabled={!!revoking}
              onClick={() => revoke(key)}
              data-outside-key-revoke={key.credentialId}
            >
              {revoking === key.credentialId ? "Revoking…" : "Revoke"}
            </RowAction>
          }
        />
      ))}
      {dialog.phase === "closed" && (
        <ItemRow
          label="Make a key for a program outside Nessa"
          unavailable={listing.kind !== "ready"}
          control={
            <RowAction
              disabled={listing.kind !== "ready"}
              onClick={() => {
                setCopied(false)
                send({ type: "open" })
              }}
              data-outside-key-open=""
            >
              Make a key…
            </RowAction>
          }
        />
      )}
      {(dialog.phase === "naming" || dialog.phase === "issuing") && (
        <ItemRow
          label={
            <Input
              className="settings-terminal-rule-field settings-new-app-field"
              type="text"
              aria-label="Key name"
              placeholder="Name, such as my-dashboard"
              autoFocus
              disabled={dialog.phase === "issuing"}
              value={dialog.name}
              data-outside-key-name=""
              onChange={(event) => send({ type: "named", name: event.target.value })}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault()
                  make()
                }
                if (event.key === "Escape") send({ type: "close" })
              }}
            />
          }
          control={
            <span className="settings-installed-app-actions">
              <Choice
                label="What it may do"
                value={dialog.scope}
                options={SCOPES}
                onChange={(scope) => send({ type: "scoped", scope })}
                data-outside-key-scope=""
              />
              <RowAction
                disabled={dialog.phase === "issuing" || dialog.name.trim() === ""}
                onClick={make}
                data-outside-key-make=""
              >
                {dialog.phase === "issuing" ? "Making…" : "Make"}
              </RowAction>
              <RowAction
                onClick={() => send({ type: "close" })}
                data-outside-key-cancel=""
              >
                Cancel
              </RowAction>
            </span>
          }
        />
      )}
      {dialog.phase === "naming" && dialog.failure && (
        <p role="alert" className="settings-boat-note" data-outside-key-failure="">
          Couldn’t make the key: {dialog.failure}
        </p>
      )}
      {dialog.phase === "showing" && (
        <ItemRow
          label={dialog.secret ? `Key for ${dialog.name}` : dialog.name}
          detail={
            dialog.secret
              ? "Shown only now. Keep it somewhere private."
              : "This key was made, but its secret was already shown once. Revoke it and make another."
          }
          control={
            <span className="settings-installed-app-actions">
              {dialog.secret && writeClipboard && (
                <RowAction
                  onClick={() => {
                    const secret = dialog.secret
                    if (secret)
                      void writeClipboard(secret).then(
                        () => setCopied(true),
                        (error: unknown) =>
                          setProblem(`Couldn’t copy the key: ${words(error)}`),
                      )
                  }}
                  data-outside-key-copy=""
                >
                  {copied ? "Copied" : "Copy"}
                </RowAction>
              )}
              <RowAction onClick={() => send({ type: "close" })} data-outside-key-done="">
                Done
              </RowAction>
            </span>
          }
        >
          {dialog.secret && (
            <code className="settings-outside-key-secret" data-outside-key-secret="">
              {dialog.secret}
            </code>
          )}
        </ItemRow>
      )}
      {problem && (
        <p role="alert" className="settings-boat-note" data-outside-key-problem="">
          {problem}
        </p>
      )}
    </Group>
  )
}

function made(issuedAt: number): string {
  return new Date(issuedAt * 1000).toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
    year: "numeric",
  })
}

function words(error: unknown): string {
  return error instanceof Error && error.message
    ? error.message
    : "the gateway did not answer"
}
