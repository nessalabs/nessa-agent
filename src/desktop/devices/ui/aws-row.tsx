import type { ReactNode } from "react"
import { DesktopIcon } from "../../ui/icons"
import { ListRow } from "../../ui/list-row"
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
          <ListRow
            as="button"
            className="aws-row"
            disabled={disabled}
            aria-busy={after !== undefined || undefined}
            onClick={() => onPick(id)}
            leading={<AwsTileMark mark={mark} />}
            title={name}
            description={detail}
            trailing={after ?? <DesktopIcon name="chevronRight" size={16} />}
            {...{ [`data-aws-${kind}`]: id }}
          />
        </li>
      ))}
    </ul>
  )
}
