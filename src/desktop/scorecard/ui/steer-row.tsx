import { useId } from "react"
import { Checkbox } from "@nessa-ui/react/checkbox"
import { dayLabel } from "../../model/day-label"
import type { Steer } from "../model/scorecard"
import { steerNames } from "../model/words"

export const steerLine = ({ words, kind, target }: Steer): string =>
  words === null ? `${steerNames[kind]}${target ? ` to ${target}` : ""}` : `“${words}”`

export function SteerRow({
  steer,
  now,
  isPicked,
  isHeld,
  isOpen,
  onPick,
  onOpen,
}: {
  steer: Steer
  now: number
  isPicked: boolean
  isHeld: boolean
  isOpen: boolean
  onPick: (isPicked: boolean) => void
  onOpen: (isOpen: boolean) => void
}) {
  const story = useId()
  const line = steerLine(steer)
  return (
    <li data-steer={steer.id}>
      <div className="scorecard-steer">
        <Checkbox
          className="scorecard-check"
          aria-label={`Select ${line}`}
          checked={isPicked}
          disabled={isHeld}
          onChange={(event) => onPick(event.currentTarget.checked)}
        />
        <button
          type="button"
          aria-expanded={isOpen}
          aria-controls={isOpen ? story : undefined}
          onClick={() => onOpen(!isOpen)}
        >
          <span className="scorecard-cut" title={line}>
            {line}
          </span>
          <span className="scorecard-end">
            {steer.sentAtMs === null
              ? dayLabel(steer.atMs, now)
              : `Sent ${dayLabel(steer.sentAtMs, now)}`}
          </span>
        </button>
      </div>
      {isOpen ? (
        <dl id={story} className="scorecard-story">
          <dt>{steerNames[steer.kind]}</dt>
          <dd>{steer.chatTitle}</dd>
          <dt>Before</dt>
          <dd>
            {steer.before}
            {steer.target ? <code>{steer.target}</code> : null}
          </dd>
          {steer.after ? (
            <>
              <dt>After</dt>
              <dd>{steer.after}</dd>
            </>
          ) : null}
        </dl>
      ) : null}
    </li>
  )
}
