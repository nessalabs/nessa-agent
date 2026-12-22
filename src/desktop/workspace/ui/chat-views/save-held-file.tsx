import { Download } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import { Tooltip } from "@nessa-ui/react/tooltip"
import type { SavingFile } from "../artifacts/use-save-shown"
import { useSaveHeldFile, type HeldFile } from "../../../../conversation"

export function SaveHeldFile({
  sessionId,
  file,
  name,
  ...data
}: {
  sessionId: string
  file: HeldFile
  name: string
} & Record<`data-${string}`, string>) {
  return <SaveFileButton {...useSaveHeldFile(sessionId, file, name)} {...data} />
}

export function SaveFileButton({
  saving,
  save,
  ...data
}: SavingFile & Record<`data-${string}`, unknown>) {
  if (!save) return null
  return (
    <Tooltip side="bottom">
      <Button
        variant="ghost"
        size="icon"
        className="artifact-action"
        label={saving.state === "failed" ? "Not saved · Try again" : "Save a copy…"}
        disabled={saving.state === "saving"}
        onClick={save}
        {...data}
      >
        <Download />
      </Button>
    </Tooltip>
  )
}
