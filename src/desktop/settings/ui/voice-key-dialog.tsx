import { useContext, useId, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { useVaultUnlock } from "../../../vault"
import { VoiceKeyContext } from "./settings-wiring"

export function VoiceKeyDialog({
  onClose,
  forCall = false,
}: {
  onClose: (saved: boolean) => void
  forCall?: boolean
}) {
  const gateway = useContext(VoiceKeyContext)
  const ensure = useVaultUnlock()
  const keyId = useId()
  const [key, setKey] = useState("")
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const save = async (typed: string) => {
    if (!gateway || busy) return
    setBusy(true)
    try {
      if (!(await ensure())) {
        setError("Unlock Nessa to save the key.")
        return
      }
      const outcome = await gateway.save(typed)
      if (outcome.kind === "read") onClose(outcome.keySaved)
      else setError(outcome.sentence)
    } finally {
      setBusy(false)
    }
  }
  return (
    <Dialog
      open
      size="sm"
      data-voice-key="dialog"
      onOpenChange={(open) => {
        if (!open) onClose(false)
      }}
      title={forCall ? "Add your OpenAI key" : "OpenAI API key"}
      description={
        forCall
          ? "Voice talks through OpenAI, whichever agent runs this chat. The key stays in your vault."
          : undefined
      }
    >
      <form
        className="settings-surface settings-key-form"
        onSubmit={(event) => {
          event.preventDefault()
          const typed = key.trim()
          if (typed) void save(typed)
        }}
      >
        <div className="settings-boat-fields">
          <input
            id={keyId}
            aria-label="OpenAI API key"
            className="settings-input"
            type="password"
            autoComplete="off"
            spellCheck={false}
            placeholder="sk-…"
            value={key}
            onChange={(event) => setKey(event.target.value)}
            disabled={busy || !gateway}
            data-voice-key="input"
          />
          <button
            className="settings-button"
            type="submit"
            disabled={!key.trim() || busy || !gateway}
            data-voice-key="save"
          >
            {busy ? "Saving…" : forCall ? "Save and talk" : "Save"}
          </button>
        </div>
        {error && (
          <p role="alert" className="settings-boat-note">
            {error}
          </p>
        )}
      </form>
    </Dialog>
  )
}

export function VoiceKeyButton({
  children,
  onSaved,
  className,
}: {
  children: ReactNode
  onSaved?: () => void
  className?: string
}) {
  const [open, setOpen] = useState(false)
  return (
    <>
      <Button
        variant="tinted"
        shape="pill"
        size="26"
        className={className}
        data-voice-key="add"
        onClick={() => setOpen(true)}
      >
        {children}
      </Button>
      {open ? (
        <VoiceKeyDialog
          onClose={(saved) => {
            setOpen(false)
            if (saved) onSaved?.()
          }}
        />
      ) : null}
    </>
  )
}
