import { ProportionBar } from "@nessa-ui/react/proportion-bar"
import { StatusLabel, type StatusLabelTone } from "@nessa-ui/react/status-label"
import type { ReactNode } from "react"
import { useNow } from "../../../clock"
import { DesktopIcon } from "../../ui/icons"
import { ListRow } from "../../ui/list-row"
import {
  clock,
  lowered,
  rowWords,
  type AwsGroupState,
  type AwsProgress,
  type AwsProgressRow,
} from "../model/aws-progress"
import { kindOf } from "../model/aws-stack"
import { AwsResourceTile, awsHue } from "./aws-resource-tile"
import { useOpened } from "./aws-resources"

type Shown = AwsProgressRow["state"] | AwsGroupState

const tones: Readonly<Record<Shown, StatusLabelTone>> = {
  waiting: "neutral",
  working: "active",
  undoing: "active",
  done: "good",
  failed: "bad",
  stopped: "neutral",
  undone: "neutral",
  kept: "neutral",
}

const turning = (
  <svg className="aws-turning" viewBox="0 0 16 16" fill="none" stroke="currentColor">
    <circle cx="8" cy="8" r="6" strokeWidth="2" opacity="0.25" />
    <path d="M14 8a6 6 0 0 0-6-6" strokeWidth="2" strokeLinecap="round" />
  </svg>
)

function State({
  state,
  moving,
  children,
}: {
  state: Shown
  moving: boolean
  children: ReactNode
}) {
  const turns = moving && (state === "working" || state === "undoing")
  return (
    <StatusLabel
      tone={tones[state]}
      icon={turns ? turning : state === "waiting" ? null : undefined}
      className="aws-state"
    >
      {children}
    </StatusLabel>
  )
}

export function AwsProgressView({
  progress,
  offer,
  moving,
}: {
  progress: AwsProgress
  offer: "create" | "update"
  moving: boolean
}) {
  const groups = useOpened()
  const ticking = useNow(1_000)
  const now = moving ? ticking : (progress.endedAtMs ?? ticking)
  const word = offer === "create" ? "created" : "updated"
  return (
    <>
      <div className="aws-cost">
        <p className="aws-total">
          <span data-aws-made>{progress.done}</span>
          <span className="devices-muted">
            of {progress.total} {word}
          </span>
          {progress.beganAtMs !== undefined && (
            <span className="devices-muted aws-elapsed">
              {clock(progress.beganAtMs, now)}
            </span>
          )}
        </p>
        <ProportionBar
          max={progress.total}
          segments={progress.groups.map(({ group, done }) => ({
            id: group.id,
            label: group.name,
            value: done,
            color: awsHue(group.hue),
          }))}
          formatValue={(value) => `${value} ${word}`}
        />
      </div>
      <ul className="aws-tree" aria-label="Progress" data-aws-work>
        {progress.groups.map(({ group, rows, done, state, says }) => {
          const open = groups.has(group.id)
          return (
            <li key={group.id}>
              <ListRow
                as="button"
                className="aws-row"
                aria-expanded={open}
                onClick={() => groups.toggle(group.id)}
                leading={<AwsResourceTile glyph={group.glyph} hue={group.hue} />}
                title={group.name}
                description={says}
                trailing={
                  <>
                    <State state={state} moving={moving}>
                      {done} of {rows.length}
                    </State>
                    <span className="aws-chevron">
                      <DesktopIcon name="chevronRight" size={16} />
                    </span>
                  </>
                }
                data-aws-work-row={group.id}
                data-state={state}
              />
              {open && (
                <ul className="aws-branch" aria-label={group.name}>
                  {rows.map((row) => {
                    const kind = kindOf(row.kind)
                    return (
                      <li key={row.id}>
                        <ListRow
                          className="aws-row aws-row-still"
                          leading={
                            <AwsResourceTile
                              glyph={kind.glyph}
                              hue={kind.hue}
                              size="sm"
                            />
                          }
                          title={row.name}
                          description={row.detail}
                          trailing={
                            <State state={row.state} moving={moving}>
                              {rowWords(row, now, progress.undoing, offer)}
                            </State>
                          }
                          data-aws-made-row={row.id}
                          data-state={row.state}
                        />
                      </li>
                    )
                  })}
                </ul>
              )}
            </li>
          )
        })}
      </ul>
    </>
  )
}

export function AwsWhy({ progress }: { progress: AwsProgress }) {
  return (
    <>
      {progress.failed && (
        <div className="aws-why" role="alert" data-aws-why>
          <p>
            <b>AWS could not finish: {lowered(progress.failed.name)}</b>
          </p>
          {progress.failed.reason !== undefined && (
            <p>AWS says: “{progress.failed.reason}”</p>
          )}
        </div>
      )}
      {progress.kept.length > 0 && (
        <p className="devices-muted" data-aws-kept>
          AWS kept these because they can hold data:{" "}
          {progress.kept.map(lowered).join(", ")}. They stay in your account and can cost
          money. If you don’t need them, delete them in the AWS console.
        </p>
      )}
    </>
  )
}
