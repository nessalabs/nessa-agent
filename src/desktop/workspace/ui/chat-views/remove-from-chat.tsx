import { IconButton } from "../../../ui/icon-button"

export function RemoveFromChat({
  standing,
  refused,
  onRemove,
}: {
  standing: boolean
  refused: boolean
  onRemove: () => void
}) {
  return (
    <>
      {refused ? (
        <span className="artifact-toolbar-note chat-companion-refused" role="alert">
          Couldn’t remove it. Try again.
        </span>
      ) : null}
      {standing ? (
        <IconButton
          icon="delete"
          label="Remove from chat"
          className="artifact-action"
          onClick={onRemove}
        />
      ) : null}
    </>
  )
}
