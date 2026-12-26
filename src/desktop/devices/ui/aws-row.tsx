import type { ReactNode } from "react"
import { AwsTileMark, type AwsMark } from "./aws-marks"

export interface AwsRowItem {
  readonly id: string
  readonly name: string
  readonly detail?: string
  readonly mark: AwsMark
  readonly after?: ReactNode
}

export function AwsRows({
  label,
  kind,
  items,
  disabled,
  onPick,
}: {
  label: string
  kind: "profile" | "account" | "role"
  items: readonly AwsRowItem[]
  disabled: boolean
  onPick: (id: string) => void
}) {
  return (
    <ul className="aws-rows" aria-label={label}>
      {items.map(({ id, name, detail, mark, after }) => (
        <li key={id}>
          <button
            type="button"
            className="aws-row"
            disabled={disabled}
            onClick={() => onPick(id)}
            {...{ [`data-aws-${kind}`]: id }}
          >
            <AwsTileMark mark={mark} />
            <span className="aws-row-words">
              <span className="aws-row-name">{name}</span>
              {detail !== undefined && (
                <span className="devices-muted aws-row-detail">{detail}</span>
              )}
            </span>
            {after ?? (
              <svg
                className="aws-row-go"
                viewBox="0 0 16 16"
                aria-hidden="true"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.6"
                strokeLinecap="round"
                strokeLinejoin="round"
              >
                <path d="m6 3 5 5-5 5" />
              </svg>
            )}
          </button>
        </li>
      ))}
    </ul>
  )
}
