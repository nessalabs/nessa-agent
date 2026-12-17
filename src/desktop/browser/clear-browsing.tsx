import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { CheckboxList } from "@nessa-ui/react/checkbox-list"
import { Dialog } from "@nessa-ui/react/dialog"
import { clearHistory } from "./browser-everyday"
import { signOutOfAllSites } from "./browser-session"
import { useBrowserOverlay } from "./overlay-hold"

type Part = "history" | "site-data"

/**
 * What a browser's Clear browsing data does here. Cookies, cache and site
 * data live in the one kept browser profile, so clearing them is the same
 * wipe as Settings › Browser › Sign out of all: every open page is closed,
 * the profile's store is removed, and the pages reopen signed out. That wipe
 * also removes history, the downloads list and site permissions, which is
 * why its row says so.
 */
export function ClearBrowsingDialog({ onClose }: { onClose: () => void }) {
  const [parts, setParts] = useState<Part[]>(["history"])
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState("")
  useBrowserOverlay(true)
  async function clear() {
    setBusy(true)
    setError("")
    try {
      if (parts.includes("site-data")) {
        const answer = await signOutOfAllSites()
        if (answer.kind === "refused") {
          setError(answer.message)
          return
        }
      } else if (parts.includes("history")) await clearHistory()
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
          <Button variant="outline" disabled={busy} onClick={onClose}>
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
              "Signs you out of every site, and also clears history, downloads and site permissions.",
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
