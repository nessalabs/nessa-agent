import { useId, useState } from "react"
import { artifactBounds } from "@nessa/client"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Input } from "@nessa-ui/react/input"
import { artifactNamed, artifactNameParts } from "../../workspace/model/artifacts"

export function RenameArtifact({
  name,
  onRename,
  onClose,
}: {
  name: string
  onRename: (name: string) => void
  onClose: () => void
}) {
  const { stem, extension } = artifactNameParts(name)
  const [typed, setTyped] = useState(stem)
  const form = useId()
  const next = artifactNamed(typed, extension, artifactBounds.nameBytes)
  return (
    <Dialog
      open
      size="sm"
      title="Rename"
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
          aria-label="Name"
          value={typed}
          autoFocus
          spellCheck={false}
          onFocus={(event) => event.target.select()}
          onChange={(event) => setTyped(event.target.value)}
        />
      </form>
    </Dialog>
  )
}
