/**
 * Settings › Accounts › Default cloud: where a thread's VM is made when its
 * channel names no cloud (a chat in the default channel, a pool's overflow),
 * and where a project moves to. Shown while two clouds are connected, and while
 * the chosen one is not connected and another is. With only the chosen one
 * there is nothing to choose.
 */
import { useContext, useEffect, useState } from "react"
import { setting } from "../../settings/model/settings-catalogue"
import { useAgent37Gateway } from "../../settings/ui/settings-wiring"
import { Choice, FoundSetting, ItemRow } from "../../settings/ui/settings-controls"
import { cloudChoices, type Cloud } from "../model/clouds"
import { useCloudStates } from "./cloud-states"

export function DefaultCloudRow({ seen }: { seen?: unknown }) {
  // The gateway's cloud choice is read and changed through the same
  // client the Agent37 row uses.
  const gateway = useAgent37Gateway()
  const entry = setting("cloud-choice")
  const found = useContext(FoundSetting) === "cloud-choice"
  const states = useCloudStates(seen)
  const [cloud, setCloud] = useState<Cloud>()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState("")
  const connected = (id: Cloud) => states[id] === "connected"
  const offered = cloudChoices(connected)
  const ready = offered.filter((each) => !each.disabled).length
  const choosing =
    ready >= 2 || (ready === 1 && cloud !== undefined && states[cloud] === "disconnected")
  useEffect(() => {
    if (!gateway || ready === 0) return
    let live = true
    gateway.cloud().then(
      (choice) => live && setCloud(choice.cloud),
      () => live && setError("The default cloud could not be read."),
    )
    return () => {
      live = false
    }
  }, [gateway, ready, seen])
  if (!gateway || !choosing) return null
  return (
    <ItemRow
      setting="cloud-choice"
      found={found}
      label={entry.label}
      detail={error || entry.detail}
      unavailable={cloud === undefined || busy}
      data-cloud-choice={cloud ?? "reading"}
      control={
        <Choice
          label={entry.label}
          value={cloud}
          options={offered.map(({ id, label, disabled }) => ({ id, label, disabled }))}
          onChange={(next: Cloud) => {
            setBusy(true)
            setError("")
            gateway
              .chooseCloud(next)
              .then(
                (choice) => setCloud(choice.cloud),
                () => setError("The default cloud could not be changed. Try again."),
              )
              .finally(() => setBusy(false))
          }}
        />
      }
    />
  )
}
