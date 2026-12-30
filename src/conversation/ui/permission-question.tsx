import { deadlinePendingLine } from "@nessa/client/internal"
import { useNow } from "../../clock"
import type { PermissionAsk } from "../model/permission-ask"
import { allowedTogether, askChoices, lastingLabel } from "../model/permission-choices"
import { askWords } from "../model/permission-words"
import { askKey } from "../model/panel-asks"
import { shownCommand } from "../model/said"
import { QuestionDock, type DockChoice } from "./question-dock"
import { Saying } from "./saying"
import type { PermissionAsks } from "./use-permission-asks"

const LAST_MINUTE_MS = 60_000

const lastMinute = (deadline: PermissionAsk["deadline"], now: number) =>
  deadline !== undefined && deadline.dueAtMs - now <= LAST_MINUTE_MS

export function PermissionQuestion({
  asks,
  agent,
  gatewayAvailable,
  onEnd,
}: {
  asks: PermissionAsks
  agent: string
  gatewayAvailable: boolean
  onEnd?: () => void
}) {
  const now = useNow(1000)
  const { front, desk } = asks
  if (!front)
    return asks.loading ? (
      <div className="question-dock" role="group" aria-label="Permission question">
        <div className="question-dock-head">
          <p className="question-dock-title" role="status">
            {asks.failed ? "Couldn’t load this question" : "Loading this question"}
          </p>
        </div>
        <div className="question-dock-row">
          {asks.failed ? (
            <button
              type="button"
              className="question-dock-deny"
              disabled={!gatewayAvailable}
              onClick={() => {
                asks.tryAgain()
                onEnd?.()
              }}
            >
              Try again
            </button>
          ) : null}
        </div>
      </div>
    ) : null

  const words = askWords(front, agent)
  const { allow, deny, always, never } = askChoices(front)
  const facts = front.deadline
    ? [
        ...words.facts,
        { name: "No answer", value: deadlinePendingLine(front.deadline, now) },
      ]
    : words.facts
  const lasting = (choice: typeof always): readonly DockChoice[] =>
    choice
      ? [
          {
            key: choice.id,
            label: lastingLabel(front, choice),
            choose: () => asks.answer(choice),
          },
        ]
      : []
  const covered = asks.covered
  const several = allowedTogether(front) && asks.asks.filter(allowedTogether).length > 1
  const choices: readonly DockChoice[] = [
    ...(several && (desk.covers === undefined || covered.length > 1)
      ? [
          {
            key: "all",
            label: [
              `Allow ${covered.length === asks.total ? "all" : "these"} ${covered.length}`,
            ],
            choose: asks.allowCovered,
          },
        ]
      : []),
    ...lasting(always),
    ...lasting(never),
  ]
  const corner = [
    ...(asks.total > 1 ? [`1 of ${asks.total}`] : []),
    ...(lastMinute(front.deadline, now)
      ? [front.deadline?.effect === "allow" ? "Allows in 1 min" : "1 min left"]
      : []),
  ].join(", ")
  return (
    <QuestionDock
      title={words.title}
      detail={words.detail}
      command={words.command}
      facts={facts}
      corner={corner}
      open={desk.details}
      onToggleOpen={asks.toggleDetails}
      choices={choices}
      choicesOpen={desk.covers !== undefined}
      onToggleChoices={asks.toggleChoices}
      covers={
        covered.length > 1 ? (
          <ul className="question-dock-covers" aria-label="Allow all covers">
            {covered.map((ask) => {
              const each = askWords(ask, agent)
              return (
                <li key={askKey(ask)}>
                  <Saying said={each.title} />
                  {each.detail ? (
                    <span>
                      <Saying said={each.detail} />
                    </span>
                  ) : null}
                  {each.command === undefined ? null : (
                    <code>{shownCommand(each.command)}</code>
                  )}
                </li>
              )
            })}
          </ul>
        ) : null
      }
      ready={asks.ready}
      pending={asks.pending}
      onAllow={allow ? () => asks.answer(allow) : undefined}
      onDeny={() => asks.answer(deny)}
      onEnd={onEnd}
    />
  )
}
