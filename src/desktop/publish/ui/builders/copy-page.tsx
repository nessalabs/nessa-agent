import { useId, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { ChoiceMenu } from "../../../ui/choice-menu"
import { copyFrom, type Brought, type CopyChoice } from "../../model/bring"
import { maySend } from "../../../cloud/model/held"
import { ShareFrame } from "../share-frame"
import { isBusy, PressNote } from "./press-note"
import { useBroughtOnce } from "./use-building"
import "./builders.css"

const noPlaces: readonly CopyChoice[] = []

export function CopyPage({
  url,
  places = noPlaces,
  startsAt,
  onClose,
  onOpen,
}: {
  url?: string
  places?: readonly CopyChoice[]
  startsAt?: CopyChoice
  onClose: () => void
  onOpen: (brought: Brought, chosen: CopyChoice | undefined) => void
}) {
  const [chosen, setChosen] = useState(startsAt)
  const { change, press, note } = useBroughtOnce((brought) => onOpen(brought, chosen))
  const [typed, setTyped] = useState("")
  const form = useId()
  const from = copyFrom(url ?? typed, chosen?.place)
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
          if (from && !isBusy(change)) press(from)
        }}
      >
        <p className="publish-lead">
          You get the app and its code, empty. Nothing people wrote comes along.
        </p>
        {url === undefined ? (
          <div className="publish-field">
            <input
              aria-label="Link to the app"
              placeholder="Paste a nessa.page link"
              value={typed}
              readOnly={isBusy(change)}
              autoFocus
              spellCheck={false}
              onChange={(event) => setTyped(event.target.value)}
            />
          </div>
        ) : null}
      </form>
      {chosen && places.length > 1 ? (
        <div className="publish-row building-place">
          <span className="publish-row-text">Put it in</span>
          <ChoiceMenu
            tone="quiet"
            align="end"
            className="publish-pick"
            label="Put it in"
            value={chosen.id}
            options={
              places.some(({ id }) => id === chosen.id) ? places : [chosen, ...places]
            }
            disabled={!maySend(change)}
            onChange={(id) => setChosen(places.find((each) => each.id === id))}
          />
        </div>
      ) : null}
      <PressNote note={note} isRetriedBelow />
    </ShareFrame>
  )
}
