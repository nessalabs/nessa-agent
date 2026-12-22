import { ChoiceMenu } from "../../ui/choice-menu"
import {
  allEnvironments,
  type EnvironmentChoice,
  type EnvironmentPick,
} from "../model/environment-reach"

const all = "all"
const one = (id: string) => `one:${id}`

export function EnvironmentPicker({
  pick,
  onPick,
}: {
  pick: EnvironmentPick
  onPick: (choice: EnvironmentChoice) => void
}) {
  const options = [
    ...(pick.offersAll ? [{ id: all, label: "All environments" }] : []),
    ...pick.options.map((each) => ({
      id: one(each.id),
      label: each.online ? each.name : `${each.name} (offline)`,
    })),
  ]
  const { shown } = pick
  return (
    <ChoiceMenu
      className="settings-environment"
      tone="quiet"
      align="end"
      label="Environment"
      data-settings-environment={shown.kind === "all" ? all : shown.id}
      value={shown.kind === "all" ? all : one(shown.id)}
      options={options}
      onChange={(next) => {
        const found = pick.options.find((each) => one(each.id) === next)
        onPick(found ? { kind: "one", id: found.id } : allEnvironments)
      }}
    />
  )
}
