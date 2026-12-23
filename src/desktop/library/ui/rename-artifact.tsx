import { useId, useRef, useState } from "react"
import { artifactBounds } from "@nessa/client/internal"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Input } from "@nessa-ui/react/input"
import { artifactNamed, artifactNameParts } from "../../workspace/model/artifacts"
import { nameFaultWords } from "./name-words"

export function RenameArtifact({
  name,
  title,
  onRename,
  onClose,
  onReturnFocus,
}: {
  name: string
  title?: string
  onRename: (name: string) => void
  onClose: () => void
  onReturnFocus: () => void
}) {
  const { stem, extension } = artifactNameParts(name)
  const [start] = useState(title ?? stem)
  const [typed, setTyped] = useState(start)
  const form = useId()
  const reason = useId()
  const field = useRef<HTMLInputElement>(null)
  const { name: next, fault } = artifactNamed(typed, extension, artifactBounds.nameBytes)
  const same = typed.trim() === start.trim()
  const told =
    same || fault === undefined || fault === "empty" ? null : nameFaultWords[fault]
  return (
    <Dialog
      open
      size="sm"
      title="Rename"
      initialFocus={field}
      onReturnFocus={onReturnFocus}
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
      data-library-rename=""
      footer={
        <>
          <Button variant="tinted" size="30" onClick={onClose}>
            Cancel
          </Button>
          <Button
            type="submit"
            form={form}
            variant="inverse"
            size="30"
            disabled={next === undefined || same}
          >
            Rename
          </Button>
        </>
      }
    >
      <form
        id={form}
        onSubmit={(event) => {
          event.preventDefault()
          if (next === undefined || same) return
          onClose()
          onRename(next)
        }}
      >
        <Input
          ref={field}
          aria-label="Name"
          aria-invalid={told !== null || undefined}
          aria-describedby={told === null ? undefined : reason}
          value={typed}
          spellCheck={false}
          onFocus={(event) => event.target.select()}
          onChange={(event) => setTyped(event.target.value)}
        />
        {told === null ? null : (
          <p id={reason} className="library-note library-name-fault" role="alert">
            {told}
          </p>
        )}
      </form>
    </Dialog>
  )
}
