import { useEffect, useReducer, useRef } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Input } from "@nessa-ui/react/input"
import type { AgentId } from "../../../onboarding/model/onboarding"
import { AgentMark } from "../../../onboarding/ui/agent-mark"
import {
  initialModelKeys,
  keyProviders,
  keyReady,
  modelKeysReducer,
  providerNames,
  type KeyChange,
  type KeyProvider,
  type ModelKeys,
} from "../model/model-keys"
import type { Shown } from "../model/team-reads"
import { ReadFailure } from "./read-failure"
import { keyRefusalText } from "./refusal-text"

const chatsOf: Readonly<Record<KeyProvider, { agent: AgentId; words: string }>> = {
  anthropic: { agent: "claude", words: "Claude chats" },
  openai: { agent: "codex", words: "Codex chats" },
}

export function ModelKeysSection({
  keys,
  forbidden,
  refusalCode,
  onChange,
}: {
  keys: Shown<ModelKeys>
  forbidden: boolean
  refusalCode: (error: unknown) => string | undefined
  onChange: (change: KeyChange) => Promise<void>
}) {
  const [state, dispatch] = useReducer(modelKeysReducer, initialModelKeys)
  const sent = useRef(0)

  useEffect(() => {
    if (state.kind !== "sending" || sent.current === state.seq) return
    sent.current = state.seq
    const seq = state.seq
    onChange(state.change).then(
      () => dispatch({ type: "settled", seq }),
      (error: unknown) => dispatch({ type: "refused", seq, code: refusalCode(error) }),
    )
  }, [state, onChange, refusalCode])

  const read = keys.kind === "read" && !keys.stale ? keys.value : undefined
  const stale = keys.kind === "read" ? keys.stale : undefined
  const busy = state.kind !== "idle"
  const adding =
    state.kind === "adding"
      ? state
      : state.kind === "sending" && state.change.kind === "set"
        ? { provider: state.change.provider, key: state.change.key, refusal: undefined }
        : undefined

  return (
    <div className="teams-section" data-model-keys="">
      <div className="teams-section-head">
        <h3>Model keys</h3>
      </div>
      {read?.fallsBackToOrganization ? (
        <p className="teams-quiet" data-model-keys-fallback="">
          The organization’s key pays where this team has none.
        </p>
      ) : null}
      <p className="teams-refusal" role="status">
        {state.kind === "idle" && state.refusal ? keyRefusalText(state.refusal) : null}
      </p>
      <div className="teams-card">
        {forbidden ? (
          <p className="teams-empty">
            Only an admin of this organization adds model keys.
          </p>
        ) : keys.kind === "failed" ? (
          <ReadFailure text="Model keys couldn’t be read." retry={keys.retry} />
        ) : stale ? (
          <ReadFailure text="Model keys couldn’t be read again." retry={stale.retry} />
        ) : null}
        {read
          ? keyProviders.map((provider) => {
              const held = read.keys.includes(provider)
              const name = providerNames[provider]
              return (
                <div
                  key={provider}
                  className="teams-item"
                  data-model-key={provider}
                  data-key-held={held || undefined}
                >
                  <span className="teams-profile-mark">
                    <AgentMark id={chatsOf[provider].agent} name={name} />
                  </span>
                  <span className="teams-row-text">
                    <span className="teams-row-name">{name}</span>
                    <span className="teams-row-detail">{chatsOf[provider].words}</span>
                  </span>
                  <span className="teams-row-side">
                    <span>{held ? "Key added" : "No key"}</span>
                    {held ? (
                      <button
                        type="button"
                        className="teams-text-button"
                        data-quiet=""
                        aria-label={`Remove the ${name} key`}
                        disabled={busy}
                        onClick={() => dispatch({ type: "clear", provider })}
                      >
                        Remove
                      </button>
                    ) : null}
                    <button
                      type="button"
                      className="teams-text-button"
                      aria-label={`${held ? "Replace" : "Add"} the ${name} key`}
                      disabled={busy}
                      onClick={() => dispatch({ type: "add", provider })}
                    >
                      {held ? "Replace" : "Add"}
                    </button>
                  </span>
                </div>
              )
            })
          : null}
      </div>
      {adding ? (
        <KeySheet
          provider={adding.provider}
          value={adding.key}
          refusal={adding.refusal ? keyRefusalText(adding.refusal) : undefined}
          sending={state.kind === "sending"}
          onKey={(key) => dispatch({ type: "key", key })}
          onSave={() => dispatch({ type: "save" })}
          onCancel={() => dispatch({ type: "cancel" })}
        />
      ) : null}
    </div>
  )
}

function KeySheet({
  provider,
  value,
  refusal,
  sending,
  onKey,
  onSave,
  onCancel,
}: {
  provider: KeyProvider
  value: string
  refusal: string | undefined
  sending: boolean
  onKey: (key: string) => void
  onSave: () => void
  onCancel: () => void
}) {
  const name = providerNames[provider]
  return (
    <Dialog
      open
      size="sm"
      title={`${name} key`}
      className="teams-dialog teams-profile-sheet"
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
            disabled={sending || !keyReady(value)}
            onClick={onSave}
          >
            {sending ? "Checking…" : "Save"}
          </Button>
        </>
      }
    >
      <form
        className="teams-profile-form"
        data-model-key-sheet={provider}
        onSubmit={(event) => {
          event.preventDefault()
          onSave()
        }}
      >
        <Input
          type="password"
          aria-label={`${name} API key`}
          placeholder="API key"
          autoFocus
          autoComplete="off"
          spellCheck={false}
          disabled={sending}
          value={value}
          onChange={(event) => onKey(event.target.value)}
        />
        <p className="teams-quiet">
          {chatsOf[provider].words} use it. {name} checks it before it’s saved, and it
          isn’t shown again.
        </p>
        {refusal ? (
          <p className="teams-refusal" role="status">
            {refusal}
          </p>
        ) : null}
        <button type="submit" hidden />
      </form>
    </Dialog>
  )
}
