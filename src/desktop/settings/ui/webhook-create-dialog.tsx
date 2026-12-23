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
} from "../adapters/nessa-cloud-webhooks-gateway"
import "./settings.css"
import "./webhooks-tab.css"
import { ErrorCode } from "../../cloud"
import type { NessaCloudProblem } from "../adapters/nessa-cloud-gateway"
import { DialogAlert } from "../../ui/dialog-alert"

const MAX_HOOK_LABEL_UTF8_BYTES = 80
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

export function WebhookCreateDialog({
  open,
  initialProvider = NessaCloudHookProvider.Github,
  conversations,
  busy,
  error,
  created,
  onOpenChange,
  onCreate,
  onCopy,
}: {
  open: boolean
  initialProvider?: NessaCloudHookProvider
  conversations: readonly WebhookConversationChoice[]
  busy: boolean
  error: NessaCloudProblem
  created: NessaCloudHookCreateResult | undefined
  onOpenChange: (open: boolean) => void
  onCreate: (params: NessaCloudHookCreateParams) => Promise<void>
  onCopy: (text: string) => Promise<void>
}) {
  const nameId = useId()
  const conversationInputId = useId()
  const nameInputRef = useRef<HTMLInputElement>(null)
  const wasOpenRef = useRef(false)
  const mountedRef = useRef(true)
  const openSessionRef = useRef(0)
  const copyAttemptRef = useRef(0)

  const [label, setLabel] = useState("")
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

  if (!open) return null

  const preset =
    WEBHOOK_PROVIDER_PRESETS.find((option) => option.id === provider) ??
    WEBHOOK_PROVIDER_PRESETS[0]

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
      initialFocus={created ? undefined : nameInputRef}
      onKeyDown={keepEscape}
      onOpenChange={(nextOpen) => {
        if (!nextOpen && !busy) onOpenChange(false)
      }}
      title={created ? "Webhook ready" : "New webhook"}
      description={
        created
          ? created.hook.provider === NessaCloudHookProvider.GithubApp
            ? "Paste this URL in Nessa Cloud → Integrations → GitHub. Nessa Cloud signs deliveries with its issuer key."
            : "Copy this signing secret now — it won’t be shown again."
          : "Route incoming events from an external service to a conversation."
      }
      footer={
        created ? (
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

          {created.hook.provider !== NessaCloudHookProvider.GithubApp ? (
            <div className="webhooks-secret-box">
              <div className="webhooks-secret-head">
                <p className="webhooks-secret-title">
                  Signing secret ({created.signatureHeader})
                </p>
                <Button
                  type="button"
                  size="sm"
                  variant="secondary"
                  data-webhooks="copy-created-secret"
                  onClick={() => void copyField("secret", created.signingSecret)}
                >
                  {copiedField === "secret" ? "Copied" : "Copy secret"}
                </Button>
              </div>
              <pre className="settings-code" data-webhooks="created-secret">
                {created.signingSecret}
              </pre>
            </div>
          ) : null}

          <p className="webhooks-hint">
            {WEBHOOK_PROVIDER_PRESETS.find(
              (option) => option.id === created.hook.provider,
            )?.instructions ?? preset.instructions}
          </p>

          <pre className="settings-code" data-webhooks="created-sample">
            {sampleCurlCommand(
              created.hook.url,
              created.signingSecret,
              created.hook.provider,
            )}
          </pre>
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
                label={
                  conversations.length > 0 ? (
                    "Conversation"
                  ) : (
                    <label htmlFor={conversationInputId}>Conversation</label>
                  )
                }
                control={
                  conversations.length > 0 ? (
                    <ChoiceMenu
                      label="Conversation"
                      value={conversationId}
                      options={conversationOptions}
                      onChange={setConversationId}
                      disabled={busy}
                      data-webhooks="conversation-choice"
                    />
                  ) : (
                    <input
                      id={conversationInputId}
                      type="text"
                      className="settings-input settings-form-short settings-input-mono"
                      data-webhooks="conversation-input"
                      placeholder="Conversation ID"
                      autoComplete="off"
                      spellCheck={false}
                      value={conversationId}
                      onChange={(event) => setConversationId(event.target.value.trim())}
                    />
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
