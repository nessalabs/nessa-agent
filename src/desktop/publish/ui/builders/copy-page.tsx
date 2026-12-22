import { useId, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { copyFrom, type Brought } from "../../model/bring"
import { ShareFrame } from "../share-frame"
import { isBusy, PressNote } from "./press-note"
import { useBroughtOnce } from "./use-building"
import "./builders.css"

export function CopyPage({
  url,
  onClose,
  onOpen,
}: {
  url?: string
  onClose: () => void
  onOpen: (brought: Brought) => void
}) {
  const { change, send, retry } = useBroughtOnce(onOpen)
  const [typed, setTyped] = useState("")
  const form = useId()
  const from = copyFrom(url ?? typed)
  const isOpen = isBusy(change) || change.kind === "unsure"
  return (
    <ShareFrame
      title="Make your own copy"
      onClose={onClose}
      footer={
        <>
          <Button variant="tinted" size="30" onClick={onClose}>
            Not now
          </Button>
          <Button
            type="submit"
            form={form}
            variant="inverse"
            size="30"
            disabled={!from || isBusy(change)}
          >
            {change.kind === "unsure"
              ? "Try again"
              : isBusy(change)
                ? "Copying…"
                : "Make a copy"}
          </Button>
        </>
      }
    >
      <form
        id={form}
        onSubmit={(event) => {
          event.preventDefault()
          if (change.kind === "unsure") retry()
          else if (from) send(from)
        }}
      >
        <p className="building-lead">
          You get the app and its code, empty. Nothing people wrote comes along.
        </p>
        {url === undefined ? (
          <div className="building-field">
            <input
              aria-label="Link to the app"
              placeholder="Paste a nessa.page link"
              value={typed}
              readOnly={isOpen}
              spellCheck={false}
              onChange={(event) => setTyped(event.target.value)}
            />
          </div>
        ) : null}
      </form>
      <PressNote change={change} />
    </ShareFrame>
  )
}
