import { useEffect, useState, type FormEvent } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import {
  NessaCloudHookProvider,
  type NessaCloudHookCreateParams,
  type NessaCloudHookCreateResult,
} from "@nessa/client"
import {
  sampleCurlCommand,
  WEBHOOK_PROVIDER_PRESETS,
} from "../adapters/nessa-cloud-webhooks-gateway"
import "./webhooks-tab.css"

export interface WebhookConversationChoice {
  readonly id: string
  readonly title: string
}

export function WebhookCreateDialog({
  open,
  conversations,
  busy,
  error,
  created,
  onOpenChange,
  onCreate,
  onCopy,
}: {
  open: boolean
  conversations: readonly WebhookConversationChoice[]
  busy: boolean
  error: string
  created: NessaCloudHookCreateResult | undefined
  onOpenChange: (open: boolean) => void
  onCreate: (params: NessaCloudHookCreateParams) => Promise<void>
  onCopy: (text: string) => Promise<void>
}) {
  const [label, setLabel] = useState("")
  const [provider, setProvider] = useState<NessaCloudHookProvider>(
    NessaCloudHookProvider.Github,
  )
  const [conversationId, setConversationId] = useState("")
  const [copiedField, setCopiedField] = useState<"" | "url" | "secret">("")

  useEffect(() => {
    if (!open) return
    setLabel("")
    setProvider(NessaCloudHookProvider.Github)
    setConversationId((prev) =>
      prev && conversations.some((item) => item.id === prev)
        ? prev
        : (conversations[0]?.id ?? ""),
    )
    setCopiedField("")
  }, [open, conversations])

  if (!open) return null

  const preset =
    WEBHOOK_PROVIDER_PRESETS.find((option) => option.id === provider) ??
    WEBHOOK_PROVIDER_PRESETS[0]

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault()
    const trimmed = label.trim()
    if (!trimmed || !conversationId || busy) return
    void onCreate({
      label: trimmed,
      provider,
      conversationId,
    })
  }

  const copyField = async (which: "url" | "secret", value: string) => {
    await onCopy(value)
    setCopiedField(which)
  }

  return (
    <Dialog
      open
      size="md"
      data-webhooks="create-dialog"
      onOpenChange={onOpenChange}
      title={created ? "Webhook ready" : "Create encrypted webhook"}
      description={
        created
          ? "Save the signing secret now. Nessa encrypts it in your vault and never shows it again."
          : "Events are sealed with your gateway's X25519 key before queuing and verified locally."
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
            <pre className="webhooks-code" data-webhooks="created-url">
              {created.hook.url}
            </pre>
          </div>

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
            <pre className="webhooks-code" data-webhooks="created-secret">
              {created.signingSecret}
            </pre>
          </div>

          <p className="webhooks-hint">
            {WEBHOOK_PROVIDER_PRESETS.find(
              (option) => option.id === created.hook.provider,
            )?.instructions ?? preset.instructions}
          </p>

          <pre className="webhooks-code" data-webhooks="created-sample">
            {sampleCurlCommand(
              created.hook.url,
              created.signingSecret,
              created.hook.provider,
            )}
          </pre>

          <div className="webhooks-dialog-actions">
            <Button
              type="button"
              variant="default"
              data-webhooks="done"
              onClick={() => onOpenChange(false)}
            >
              Done
            </Button>
          </div>
        </div>
      ) : (
        <form className="webhooks-dialog" onSubmit={handleSubmit}>
          {error ? (
            <p role="alert" className="webhooks-error" data-webhooks="dialog-error">
              {error}
            </p>
          ) : null}

          <label className="webhooks-field">
            <span className="webhooks-field-label">Name</span>
            <input
              type="text"
              className="webhooks-input"
              data-webhooks="label-input"
              maxLength={80}
              placeholder="GitHub PR alerts"
              value={label}
              disabled={busy}
              onChange={(event) => setLabel(event.target.value)}
            />
          </label>

          <label className="webhooks-field">
            <span className="webhooks-field-label">Provider preset</span>
            <select
              className="webhooks-select"
              data-webhooks="provider-select"
              value={provider}
              disabled={busy}
              onChange={(event) =>
                setProvider(event.target.value as NessaCloudHookProvider)
              }
            >
              {WEBHOOK_PROVIDER_PRESETS.map((option) => (
                <option key={option.id} value={option.id}>
                  {option.label} ({option.signatureHeader})
                </option>
              ))}
            </select>
          </label>

          <label className="webhooks-field">
            <span className="webhooks-field-label">Target conversation</span>
            {conversations.length > 0 ? (
              <select
                className="webhooks-select"
                data-webhooks="conversation-select"
                value={conversationId}
                disabled={busy}
                onChange={(event) => setConversationId(event.target.value)}
              >
                {conversations.map((item) => (
                  <option key={item.id} value={item.id}>
                    {item.title}
                  </option>
                ))}
              </select>
            ) : (
              <input
                type="text"
                className="webhooks-input"
                data-webhooks="conversation-input"
                placeholder="Conversation UUID"
                value={conversationId}
                disabled={busy}
                onChange={(event) => setConversationId(event.target.value.trim())}
              />
            )}
          </label>

          <p className="webhooks-hint">{preset.instructions}</p>

          <div className="webhooks-dialog-actions">
            <Button
              type="button"
              variant="secondary"
              disabled={busy}
              onClick={() => onOpenChange(false)}
            >
              Cancel
            </Button>
            <Button
              type="submit"
              variant="default"
              data-webhooks="submit-create"
              disabled={busy || label.trim() === "" || conversationId.trim() === ""}
            >
              {busy ? "Creating…" : "Create webhook"}
            </Button>
          </div>
        </form>
      )}
    </Dialog>
  )
}
