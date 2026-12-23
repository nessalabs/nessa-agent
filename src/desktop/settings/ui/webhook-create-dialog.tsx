import {
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  type FormEvent,
  type KeyboardEvent,
} from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import {
  NessaCloudHookProvider,
  type NessaCloudHookCreateParams,
  type NessaCloudHookCreateResult,
} from "@nessa/client"
import { ChoiceMenu, type ChoiceOption } from "../../ui/choice-menu"
import {
  sampleCurlCommand,
  WEBHOOK_PROVIDER_PRESETS,
  webhookPreset,
} from "../adapters/nessa-cloud-webhooks-gateway"
import "./settings.css"
import "./webhooks-tab.css"
import { ErrorCode } from "../../cloud"
import type { NessaCloudProblem } from "../adapters/nessa-cloud-gateway"
import { DialogAlert } from "../../ui/dialog-alert"

const MAX_HOOK_LABEL_UTF8_BYTES = 80
const MIN_SIGNING_SECRET_LENGTH = 8
const utf8Encoder = new TextEncoder()

const PROVIDER_CHOICE_OPTIONS: readonly ChoiceOption<NessaCloudHookProvider>[] =
  WEBHOOK_PROVIDER_PRESETS.map((option) => ({
    id: option.id,
    label: option.label,
  }))

function keepEscape(event: KeyboardEvent) {
  if (event.key === "Escape") event.stopPropagation()
}

export interface WebhookConversationChoice {
  readonly id: string
  readonly title: string
}

export type MadeWebhook = Pick<NessaCloudHookCreateResult, "hook" | "signingSecret">

export function WebhookCreateDialog({
  open,
  initialProvider = NessaCloudHookProvider.Github,
  conversations,
  busy,
  error,
  created,
  onOpenChange,
  onCreate,
  onSetSecret,
  onCopy,
}: {
  open: boolean
  initialProvider?: NessaCloudHookProvider
  conversations: readonly WebhookConversationChoice[]
  busy: boolean
  error: NessaCloudProblem
  created: MadeWebhook | undefined
  onOpenChange: (open: boolean) => void
  onCreate: (params: NessaCloudHookCreateParams) => Promise<void>
  onSetSecret: (hookId: string, signingSecret: string) => Promise<void>
  onCopy: (text: string) => Promise<void>
}) {
  const nameId = useId()
  const secretId = useId()
  const secretInputRef = useRef<HTMLInputElement>(null)
  const nameInputRef = useRef<HTMLInputElement>(null)
  const wasShownRef = useRef(false)
  const wasOpenRef = useRef(false)
  const mountedRef = useRef(true)
  const openSessionRef = useRef(0)
  const copyAttemptRef = useRef(0)

  const [label, setLabel] = useState("")
  const [secret, setSecret] = useState("")
  const [provider, setProvider] = useState<NessaCloudHookProvider>(
    NessaCloudHookProvider.Github,
  )
  const [conversationId, setConversationId] = useState("")
  const [copiedField, setCopiedField] = useState<"" | "url" | "secret">("")

  useEffect(() => {
    mountedRef.current = true
    return () => {
      mountedRef.current = false
    }
  }, [])

  useEffect(() => {
    if (open && !wasOpenRef.current) {
      openSessionRef.current += 1
      setLabel("")
      setSecret("")
      setProvider(initialProvider)
      setCopiedField("")
      setConversationId((prev) =>
        prev && conversations.some((item) => item.id === prev)
          ? prev
          : (conversations[0]?.id ?? ""),
      )
    } else if (!open && wasOpenRef.current) {
      openSessionRef.current += 1
    }
    wasOpenRef.current = open
  }, [open, conversations, initialProvider])

  useEffect(() => {
    if (!open || conversations.length === 0) return
    setConversationId((prev) =>
      prev && conversations.some((item) => item.id === prev)
        ? prev
        : (conversations[0]?.id ?? ""),
    )
  }, [open, conversations, initialProvider])

  useEffect(() => {
    setCopiedField("")
  }, [created?.hook.hookId])

  const conversationOptions = useMemo<readonly ChoiceOption<string>[]>(
    () => conversations.map((item) => ({ id: item.id, label: item.title })),
    [conversations],
  )

  const takesSecretFor =
    open && !busy && created && webhookPreset(created.hook.provider).secretIsFrom
      ? created.hook.hookId
      : undefined
  useEffect(() => {
    const isElsewhere = document.activeElement?.matches("button, input")
    if (takesSecretFor && wasShownRef.current && !isElsewhere) {
      secretInputRef.current?.focus()
    }
    wasShownRef.current = open
  }, [open, takesSecretFor])

  if (!open) return null

  const isChangingSecret = created !== undefined && !created.hook.needsSigningSecret
  const secretIsFrom = created && webhookPreset(created.hook.provider).secretIsFrom
  const givenSecret = secret.trim()
  const canSaveSecret = givenSecret.length >= MIN_SIGNING_SECRET_LENGTH && !busy

  const saveSecret = () => {
    if (created && canSaveSecret) void onSetSecret(created.hook.hookId, givenSecret)
  }

  const trimmedLabel = label.trim()
  const labelUtf8Bytes = utf8Encoder.encode(trimmedLabel).byteLength
  const labelTooLong = labelUtf8Bytes > MAX_HOOK_LABEL_UTF8_BYTES
  const canSubmit =
    labelUtf8Bytes > 0 && !labelTooLong && conversationId.length > 0 && !busy

  const submitCreate = () => {
    if (!canSubmit) return
    void onCreate({
      label: trimmedLabel,
      provider,
      conversationId,
    })
  }

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault()
    submitCreate()
  }

  const copyField = async (which: "url" | "secret", value: string) => {
    const startedSession = openSessionRef.current
    const startedCopy = ++copyAttemptRef.current
    try {
      await onCopy(value)
      if (
        mountedRef.current &&
        openSessionRef.current === startedSession &&
        copyAttemptRef.current === startedCopy
      ) {
        setCopiedField(which)
      }
    } catch {
      return
    }
  }

  const problem: NessaCloudProblem = labelTooLong
    ? {
        text: `Webhook name must be ${MAX_HOOK_LABEL_UTF8_BYTES} UTF-8 bytes or fewer.`,
      }
    : error

  return (
    <Dialog
      open
      size="md"
      className="settings-mcp-dialog"
      data-webhooks="create-dialog"
      initialFocus={secretIsFrom ? secretInputRef : created ? undefined : nameInputRef}
      onKeyDown={keepEscape}
      onOpenChange={(nextOpen) => {
        if (!nextOpen && !busy) onOpenChange(false)
      }}
      title={
        secretIsFrom
          ? isChangingSecret
            ? "Change signing secret"
            : `Connect ${secretIsFrom}`
          : created
            ? "Webhook ready"
            : "New webhook"
      }
      description={
        created
          ? created.signingSecret
            ? "Copy this signing secret now. It won’t be shown again."
            : secretIsFrom && isChangingSecret
              ? `Paste the new signing secret from ${secretIsFrom}.`
              : webhookPreset(created.hook.provider).instructions
          : "Send what happens in another service to a chat."
      }
      footer={
        secretIsFrom ? (
          <>
            <Button
              type="button"
              variant="outline"
              disabled={busy}
              data-webhooks="secret-later"
              onClick={() => onOpenChange(false)}
            >
              {isChangingSecret ? "Cancel" : "Later"}
            </Button>
            <Button
              type="button"
              data-webhooks="save-secret"
              disabled={!canSaveSecret}
              onClick={saveSecret}
            >
              {busy ? "Saving…" : "Save secret"}
            </Button>
          </>
        ) : created ? (
          <Button type="button" data-webhooks="done" onClick={() => onOpenChange(false)}>
            Done
          </Button>
        ) : (
          <>
            <Button
              type="button"
              variant="outline"
              disabled={busy}
              onClick={() => onOpenChange(false)}
            >
              Cancel
            </Button>
            <Button
              type="button"
              data-webhooks="submit-create"
              disabled={!canSubmit}
              onClick={submitCreate}
            >
              {busy ? "Creating…" : "Create webhook"}
            </Button>
          </>
        )
      }
    >
      {created ? (
        <div className="webhooks-dialog" data-webhooks="created-view">
          {secretIsFrom && error.text ? (
            <DialogAlert data-webhooks="dialog-error">{error.text}</DialogAlert>
          ) : null}
          {secretIsFrom ? <ErrorCode runId={error.runId} /> : null}
          <div className="webhooks-secret-box">
            <div className="webhooks-secret-head">
              <p className="webhooks-secret-title">Webhook URL</p>
              <Button
                type="button"
                size="sm"
                variant="secondary"
                data-webhooks="copy-created-url"
                onClick={() => void copyField("url", created.hook.url)}
              >
                {copiedField === "url" ? "Copied" : "Copy URL"}
              </Button>
            </div>
            <pre className="settings-code" data-webhooks="created-url">
              {created.hook.url}
            </pre>
          </div>

          {created.signingSecret ? (
            <div className="webhooks-secret-box">
              <div className="webhooks-secret-head">
                <p className="webhooks-secret-title">Signing secret</p>
                <Button
                  type="button"
                  size="sm"
                  variant="secondary"
                  data-webhooks="copy-created-secret"
                  onClick={() => void copyField("secret", created.signingSecret ?? "")}
                >
                  {copiedField === "secret" ? "Copied" : "Copy secret"}
                </Button>
              </div>
              <pre className="settings-code" data-webhooks="created-secret">
                {created.signingSecret}
              </pre>
            </div>
          ) : null}

          {secretIsFrom ? (
            <form
              className="webhooks-dialog"
              onSubmit={(event) => {
                event.preventDefault()
                saveSecret()
              }}
            >
              <fieldset className="settings-form" disabled={busy}>
                <SettingsGroup surface="flat">
                  <SettingsRow
                    label={<label htmlFor={secretId}>Signing secret</label>}
                    control={
                      <input
                        ref={secretInputRef}
                        id={secretId}
                        type="password"
                        className="settings-input settings-form-short"
                        data-webhooks="secret-input"
                        placeholder={`From ${secretIsFrom}`}
                        autoComplete="off"
                        spellCheck={false}
                        value={secret}
                        onChange={(event) => setSecret(event.target.value)}
                      />
                    }
                  />
                </SettingsGroup>
              </fieldset>
            </form>
          ) : null}

          {created.signingSecret ? (
            <p className="webhooks-hint">
              {webhookPreset(created.hook.provider).instructions}
            </p>
          ) : null}

          {created.signingSecret &&
          created.hook.provider === NessaCloudHookProvider.Custom ? (
            <pre className="settings-code" data-webhooks="created-sample">
              {sampleCurlCommand(created.hook.url, created.signingSecret)}
            </pre>
          ) : null}
        </div>
      ) : (
        <form className="webhooks-dialog" onSubmit={handleSubmit}>
          {problem.text ? (
            <DialogAlert data-webhooks="dialog-error">{problem.text}</DialogAlert>
          ) : null}
          <ErrorCode runId={problem.runId} />

          <fieldset className="settings-form" disabled={busy}>
            <SettingsGroup surface="flat">
              <SettingsRow
                label={<label htmlFor={nameId}>Name</label>}
                control={
                  <input
                    ref={nameInputRef}
                    id={nameId}
                    type="text"
                    className="settings-input settings-form-short"
                    data-webhooks="label-input"
                    placeholder="GitHub PR alerts"
                    autoComplete="off"
                    spellCheck={false}
                    aria-invalid={labelTooLong || undefined}
                    value={label}
                    onChange={(event) => setLabel(event.target.value)}
                  />
                }
              />

              <SettingsRow
                label="Provider"
                control={
                  <ChoiceMenu
                    label="Provider"
                    value={provider}
                    options={PROVIDER_CHOICE_OPTIONS}
                    onChange={setProvider}
                    disabled={busy}
                    data-webhooks="provider-choice"
                  />
                }
              />

              <SettingsRow
                label="Chat"
                control={
                  conversations.length > 0 ? (
                    <ChoiceMenu
                      label="Chat"
                      value={conversationId}
                      options={conversationOptions}
                      onChange={setConversationId}
                      disabled={busy}
                      data-webhooks="conversation-choice"
                    />
                  ) : (
                    <span className="settings-value" data-webhooks="no-chats">
                      No chats yet
                    </span>
                  )
                }
              />
            </SettingsGroup>
          </fieldset>
        </form>
      )}
    </Dialog>
  )
}
