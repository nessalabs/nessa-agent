import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"

export function Question({
  name,
  title,
  says,
  keep,
  confirm,
  onKeep,
  onConfirm,
}: {
  name: string
  title: string
  says: string
  keep: string
  confirm: string
  onKeep: () => void
  onConfirm: () => void
}) {
  return (
    <Dialog
      open
      size="sm"
      showCloseButton={false}
      {...{ [`data-${name}-question`]: "" }}
      title={title}
      description={says}
      onOpenChange={(open) => {
        if (!open) onKeep()
      }}
      footer={
        <>
          <Button
            type="button"
            variant="outline"
            onClick={onKeep}
            {...{ [`data-${name}-action`]: "keep" }}
          >
            {keep}
          </Button>
          <Button
            type="button"
            variant="destructive"
            onClick={onConfirm}
            {...{ [`data-${name}-action`]: "confirm" }}
          >
            {confirm}
          </Button>
        </>
      }
    />
  )
}
