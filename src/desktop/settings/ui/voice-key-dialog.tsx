import { useContext, useState } from "react"
import { useVaultUnlock } from "../../../vault"
import { setting } from "../model/settings-catalogue"
import { ConnectDialog } from "./connect-dialog"
import { VoiceKeyContext } from "./settings-wiring"

export default function VoiceKeyDialog({
  onClose,
  forCall = false,
}: {
  onClose: (saved: boolean) => void
  forCall?: boolean
}) {
  const gateway = useContext(VoiceKeyContext)
  const ensure = useVaultUnlock()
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
    <ConnectDialog
      service="openai"
      title={forCall ? "Add your OpenAI key" : "Connect OpenAI"}
      description={setting("voice").detail}
      facts={[
        { icon: "privacy", says: "Your key is kept in your vault." },
        { icon: "voice", says: "Your voice goes to OpenAI, whichever agent you use." },
        { icon: "tag", says: "OpenAI bills you for the calls." },
      ]}
      data-voice-key="dialog"
      keysPage="https://platform.openai.com/api-keys"
      keysFrom="OpenAI"
      fields={[
        {
          label: "API key",
          hint: "sk-…",
          value: key,
          onChange: setKey,
          data: { "data-voice-key": "input" },
        },
      ]}
      confirm={forCall ? "Save and talk" : "Connect OpenAI"}
      confirming={forCall ? "Saving…" : "Connecting…"}
      confirmData={{ "data-voice-key": "save" }}
      busy={busy}
      resting={!gateway}
      problem={error ?? undefined}
      onConnect={() => void save(key.trim())}
      onClose={() => onClose(false)}
    />
  )
}
