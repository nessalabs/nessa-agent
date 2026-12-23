import { useId, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { ChoiceMenu } from "../../../ui/choice-menu"
import {
  copyFrom,
  type BringFrom,
  type Brought,
  type CopyChoice,
  isSamePlace,
  type CopyPlace,
} from "../../model/bring"
import { maySend, type HeldChange } from "../../../cloud/model/held"
import { ShareFrame } from "../share-frame"
import { isBusy, PressNote } from "./press-note"
import { useBroughtOnce } from "./use-building"
import "./builders.css"

const noPlaces: readonly CopyChoice[] = []

function placeGone(change: HeldChange<BringFrom>): CopyPlace | undefined {
  return (change.kind === "refused" || change.kind === "unsure") &&
    change.refusal.kind === "place_gone" &&
    change.change.kind === "copy"
    ? change.change.place
    : undefined
}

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
  const gone = placeGone(change)
  const goesElsewhere = gone !== undefined && !isSamePlace(gone, chosen?.place)
  const options =
    !chosen || places.some(({ id }) => id === chosen.id)
      ? places
      : [{ id: chosen.id, label: chosen.label, disabled: true }, ...places]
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
            {change.kind === "unsure" && !goesElsewhere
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
      {chosen && options.length > 1 ? (
        <div className="publish-row building-place">
          <span className="publish-row-text">Put it in</span>
          <ChoiceMenu
            tone="quiet"
            align="end"
            className="publish-pick"
            label="Put it in"
            value={chosen.id}
            options={options}
            disabled={!maySend(change) && gone === undefined}
            onChange={(id) => setChosen(places.find((each) => each.id === id))}
          />
        </div>
      ) : null}
      <PressNote note={goesElsewhere ? undefined : note} isRetriedBelow />
    </ShareFrame>
  )
}
