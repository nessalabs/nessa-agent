import { useContext, useEffect, useReducer, useRef } from "react"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import { Switch } from "@nessa-ui/react/switch"
import { useVisibilityPoll } from "../../../clock"
import type { LinkedDevicesGateway } from "../adapters/linked-devices-gateway"
import {
  accountDevicesDetail,
  accountDevicesFootnote,
  accountDevicesReducer,
  initialAccountDevices,
} from "../model/account-devices"
import { sentences } from "../model/linked-device-words"
import { SettingsGroupSurface } from "./settings-controls"
import { LinkedDevicesContext } from "./settings-wiring"

export function AccountDevicesGroup({ changes }: { changes: number }) {
  const gateway = useContext(LinkedDevicesContext)
  return gateway ? <AccountChoice gateway={gateway} changes={changes} /> : null
}

function AccountChoice({
  gateway,
  changes,
}: {
  gateway: LinkedDevicesGateway
  changes: number
}) {
  const [state, dispatch] = useReducer(accountDevicesReducer, initialAccountDevices)
  const surface = useContext(SettingsGroupSurface)
  const turn = useRef(0)
  useEffect(() => {
    let current = true
    const stop = gateway.follow((connection) => {
      if (connection.type !== "connected") return
      const asked = turn.current
      void gateway.accountDevices().then((outcome) => {
        if (current && asked === turn.current) dispatch({ type: "read", outcome })
      })
    })
    return () => {
      current = false
      stop()
    }
  }, [gateway, changes])
  useVisibilityPoll({
    enabled: gateway.pollMs > 0,
    intervalMs: gateway.pollMs,
    onPoll: () => {
      const asked = turn.current
      void gateway.accountDevices().then((outcome) => {
        if (asked === turn.current) dispatch({ type: "read", outcome })
      })
    },
  })
  const choose = (always: boolean) => {
    const devices = always ? "always" : "ask"
    turn.current += 1
    dispatch({ type: "choose", devices })
    void gateway.setAccountDevices(devices).then((outcome) => {
      turn.current += 1
      dispatch({ type: "answered", outcome })
    })
  }
  return (
    <SettingsGroup
      surface={surface}
      className="settings-group"
      footnote={accountDevicesFootnote(state)}
      data-account-devices={state.saved ?? "unknown"}
    >
      <SettingsRow
        className="settings-row"
        label={sentences.accountDevices}
        detail={accountDevicesDetail(state)}
        pending={state.saving !== null}
        control={
          <Switch
            checked={(state.saving ?? state.saved) === "always"}
            disabled={state.saved === null || state.saving !== null}
            aria-label={sentences.accountDevices}
            onCheckedChange={choose}
          />
        }
      />
    </SettingsGroup>
  )
}
