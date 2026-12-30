import { useContext } from "react"
import { setting } from "../model/settings-catalogue"
import { useWorktreeValues } from "./environment-context"
import { EnvironmentUnread, readingStatus } from "./environment-notes"
import { FoundSetting, Group, ItemRow, Toggle } from "./settings-controls"

export function WorktreeSettingsRows() {
  const values = useWorktreeValues()
  const found = useContext(FoundSetting) === "share-disk-space"
  if (values && !values.isHere) return null
  const row = setting("share-disk-space")
  const field = values?.field("shareDiskSpace")
  const status = field && readingStatus(field)
  const reading = field?.reading
  const checked =
    reading?.kind === "same"
      ? reading.value
      : reading?.kind === "different"
        ? "mixed"
        : undefined
  return (
    <Group title="Worktrees">
      <ItemRow
        label={row.label}
        detail={status ?? [row.detail, field?.note].filter(Boolean).join(" ")}
        setting="share-disk-space"
        found={found}
        unavailable={checked === undefined}
        control={
          checked === undefined ? undefined : (
            <Toggle
              menuLabel={row.label}
              checked={checked}
              onChange={(shareDiskSpace) => void values?.change({ shareDiskSpace })}
            />
          )
        }
      />
      <EnvironmentUnread values={values} />
    </Group>
  )
}
