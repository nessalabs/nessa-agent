import { useEffect, useState } from "react"
import { readAskKeys, setAskKeys } from "../../../host"
import { askKeysOf, askKeysOptions, type AskKeys } from "../model/ask-keys"
import { setting } from "../model/settings-catalogue"
import { Choice, Row } from "./settings-controls"

export function AskKeysRow() {
  const [keys, setKeys] = useState<AskKeys>()
  const [busy, setBusy] = useState(false)
  useEffect(() => {
    let shown = true
    readAskKeys().then(
      (read) => {
        if (shown) setKeys(askKeysOf(read))
      },
      (error: unknown) => console.warn("Settings: the keys to ask were not read", error),
    )
    return () => {
      shown = false
    }
  }, [])
  if (keys === undefined) return null
  const choose = (next: AskKeys) => {
    setKeys(next)
    setBusy(true)
    setAskKeys(next)
      .catch((error: unknown) => {
        console.warn("Settings: the keys to ask were not saved", error)
        setKeys(keys)
      })
      .finally(() => setBusy(false))
  }
  return (
    <Row id="hold-to-ask">
      <Choice
        label={setting("hold-to-ask").label}
        value={keys}
        onChange={choose}
        options={askKeysOptions}
        busy={busy}
      />
    </Row>
  )
}
