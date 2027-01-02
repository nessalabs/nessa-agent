import { useContext } from "react"
import { usualPlacePreference } from "../../workspace/adapters/storage/usual-place-preference"
import { placeNames, usualPlaces } from "../../workspace/model/chat-base"
import { setting } from "../model/settings-catalogue"
import { useWorktreeValues } from "./environment-context"
import { EnvironmentUnread, readingStatus } from "./environment-notes"
import { Choice, FoundSetting, Group, ItemRow, Toggle } from "./settings-controls"

const choices = {
  "share-disk-space": "shareDiskSpace",
  "clear-old-worktrees": "clearOldWorktrees",
} as const

type Values = ReturnType<typeof useWorktreeValues>

export function WorktreeSettingsRows({ onChanged }: { onChanged?: () => void }) {
  const values = useWorktreeValues()
  if (values && !values.isHere) return null
  return (
    <Group title="Worktrees">
      <NewChatsRow />
      <ChoiceRow id="share-disk-space" values={values} />
      <ChoiceRow id="clear-old-worktrees" values={values} onChanged={onChanged} />
      <EnvironmentUnread values={values} />
    </Group>
  )
}

const places = usualPlaces.map((id) => ({ id, label: placeNames[id] }))

function NewChatsRow() {
  const row = setting("new-chats-work-in")
  const [place, choose] = usualPlacePreference.usePreference()
  return (
    <ItemRow
      label={row.label}
      detail={row.detail}
      setting="new-chats-work-in"
      found={useContext(FoundSetting) === "new-chats-work-in"}
      control={
        <Choice label={row.label} value={place} options={places} onChange={choose} />
      }
    />
  )
}

function ChoiceRow({
  id,
  values,
  onChanged,
}: {
  id: keyof typeof choices
  values: Values
  onChanged?: (() => void) | undefined
}) {
  const found = useContext(FoundSetting) === id
  const row = setting(id)
  const key = choices[id]
  const field = values?.field(key)
  const status = field && readingStatus(field)
  const reading = field?.reading
  const checked =
    reading?.kind === "same"
      ? reading.value
      : reading?.kind === "different"
        ? "mixed"
        : undefined
  const change = async (isOn: boolean) => {
    await values?.change({ [key]: isOn })
    onChanged?.()
  }
  return (
    <ItemRow
      label={row.label}
      detail={status ?? [row.detail, field?.note].filter(Boolean).join(" ")}
      setting={id}
      found={found}
      unavailable={checked === undefined}
      control={
        checked === undefined ? undefined : (
          <Toggle
            menuLabel={row.label}
            checked={checked}
            onChange={(isOn) => void change(isOn)}
          />
        )
      }
    />
  )
}
