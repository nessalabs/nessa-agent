import { useId, useRef, useState } from "react"
import { artifactBounds } from "@nessa/client"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Input } from "@nessa-ui/react/input"
import { artifactNamed, artifactNameParts } from "../../workspace/model/artifacts"

export function RenameArtifact({
  name,
  onRename,
  onClose,
  onReturnFocus,
}: {
  name: string
  onRename: (name: string) => void
  onClose: () => void
  onReturnFocus: () => void
}) {
  const { stem, extension } = artifactNameParts(name)
  const [typed, setTyped] = useState(stem)
  const form = useId()
  const field = useRef<HTMLInputElement>(null)
  const next = artifactNamed(typed, extension, artifactBounds.nameBytes)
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
            disabled={next === undefined || next === name}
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
          if (next === undefined || next === name) return
          onClose()
          onRename(next)
        }}
      >
        <Input
          ref={field}
          aria-label="Name"
          value={typed}
          spellCheck={false}
          onFocus={(event) => event.target.select()}
          onChange={(event) => setTyped(event.target.value)}
        />
      </form>
    </Dialog>
  )
}
