import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { CheckboxList } from "@nessa-ui/react/checkbox-list"
import { Dialog } from "@nessa-ui/react/dialog"
import { clearHistory } from "./browser-everyday"
import { useBrowserOverlay, useBrowserRuntime } from "./browser-runtime"

type Part = "history" | "site-data"

export function ClearBrowsingDialog({ onClose }: { onClose: () => void }) {
  const { session } = useBrowserRuntime()
  const [parts, setParts] = useState<Part[]>(["history"])
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState("")
  useBrowserOverlay(true)
  async function clear() {
    setBusy(true)
    setError("")
    try {
      if (parts.includes("site-data")) {
        const answer = await session.signOutAll()
        if (answer.kind === "refused") {
          setError(answer.message)
          return
        }
      } else if (parts.includes("history")) {
        const refusal = await clearHistory()
        if (refusal) {
          setError(refusal)
          return
        }
      }
      onClose()
    } finally {
      setBusy(false)
    }
  }
  return (
    <Dialog
      open
      size="md"
      title="Clear browsing data"
      className="workspace-browser-clear"
      showCloseButton={false}
      onOpenChange={(open) => {
        if (!open && !busy) onClose()
      }}
      footer={
        <>
          <Button variant="tinted" disabled={busy} onClick={onClose}>
            Cancel
          </Button>
          <Button
            variant="destructive"
            disabled={busy || parts.length === 0}
            onClick={() => void clear()}
          >
            Clear
          </Button>
        </>
      }
    >
      <CheckboxList
        className="workspace-browser-clear-list"
        aria-label="What to clear"
        value={parts}
        disabled={busy}
        count={false}
        onValueChange={(next) => setParts(next as Part[])}
        options={[
          { value: "history", label: "Browsing history" },
          {
            value: "site-data",
            label: "Cookies, cache and sign-ins",
            description:
              "Signs you out everywhere. Also clears history, downloads and permissions.",
          },
        ]}
      />
      {error ? (
        <p role="alert" className="workspace-browser-clear-error">
          {error}
        </p>
      ) : null}
    </Dialog>
  )
}
