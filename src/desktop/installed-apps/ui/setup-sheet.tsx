import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import { Switch } from "@nessa-ui/react/switch"
import { DialogAlert } from "../../ui/dialog-alert"
import { appName } from "../model/app-name"
import {
  CRITICAL_WORDS,
  canSetUp,
  sheetLayout,
  trustWords,
  type AskLine,
  type SheetEvent,
  type SheetState,
} from "../model/setup-sheet"
import "./setup-sheet.css"

export function SetupSheet({
  state,
  dispatch,
  onReturnFocus,
}: {
  state: SheetState
  dispatch: (event: SheetEvent) => void
  onReturnFocus?: () => void
}) {
  if (state.kind !== "open") return null
  const layout = sheetLayout(state.asks)
  const settable = canSetUp(state)
  const name = appName(state.appId)
  const on = (line: AskLine) => !state.off.includes(line.name)
  const row = (line: AskLine, data: Readonly<Record<string, string>> = {}) => (
    <SettingsRow
      key={line.name}
      label={line.facts.label}
      detail={line.facts.detail}
      data-setup-ask={line.name}
      {...data}
      control={
        <Switch
          checked={on(line)}
          onCheckedChange={(next) =>
            dispatch({ type: "turn", name: line.name, on: next })
          }
        />
      }
    />
  )
  return (
    <Dialog
      open
      size="md"
      title={state.purpose === "update" ? `Update ${name}` : `Set up ${name}`}
      description={<span data-setup-trust={state.trust}>{trustWords(state.trust)}</span>}
      className="setup-sheet"
      data-setup-sheet={state.appId}
      data-setup-digest={state.digest}
      data-setup-purpose={state.purpose}
      onReturnFocus={onReturnFocus}
      onOpenChange={(open) => {
        if (!open) dispatch({ type: "cancel" })
      }}
      footer={
        <>
          <Button
            variant="tinted"
            size="30"
            shape="pill"
            onClick={() => dispatch({ type: "cancel" })}
            data-setup-cancel=""
          >
            Cancel
          </Button>
          <Button
            variant="inverse"
            size="30"
            shape="pill"
            disabled={!settable}
            onClick={() => dispatch({ type: "setUp" })}
            data-setup-accept=""
          >
            {state.purpose === "update" ? "Update" : "Set up"}
          </Button>
        </>
      }
    >
      <div className="setup-sheet-body">
        {state.trust === "blocked" && (
          <DialogAlert data-setup-refused="blocked">
            Your team blocked this app, so it can’t be{" "}
            {state.purpose === "update" ? "updated" : "set up"} here.
          </DialogAlert>
        )}
        {state.trust !== "blocked" && state.unknown.length > 0 && (
          <DialogAlert data-setup-refused="unknown">
            {name} asks for {state.unknown.join(", ")}, which this version of Nessa
            doesn’t know. Update Nessa to set it up.
          </DialogAlert>
        )}
        {state.place === "sidebar" && (
          <SettingsGroup disabled={!settable}>
            <SettingsRow
              label="Show in the sidebar"
              detail="Beside Library and Projects"
              data-setup-place="sidebar"
              control={
                <Switch
                  checked={state.placeOn}
                  onCheckedChange={(next) => dispatch({ type: "turnPlace", on: next })}
                />
              }
            />
          </SettingsGroup>
        )}
        {layout.critical.length > 0 && (
          <div className="setup-sheet-critical">
            {layout.critical.map((line, index) => (
              <SettingsGroup
                key={line.name}
                title={index === 0 ? CRITICAL_WORDS : undefined}
                tone="critical"
                disabled={!settable}
              >
                {row(line, { "data-setup-critical": line.name })}
              </SettingsGroup>
            ))}
          </div>
        )}
        {layout.normal.kind === "flat"
          ? layout.normal.lines.length > 0 && (
              <SettingsGroup title="It can" disabled={!settable}>
                {layout.normal.lines.map((line) => row(line))}
              </SettingsGroup>
            )
          : layout.normal.groups.length > 0 && (
              <SettingsGroup title="It can" disabled={!settable}>
                {layout.normal.groups.map((group) => (
                  <SettingsRow
                    key={group.name}
                    label={group.name}
                    detail={group.lines
                      .map((line, at) =>
                        at === 0
                          ? line.facts.label
                          : line.facts.label.charAt(0).toLowerCase() +
                            line.facts.label.slice(1),
                      )
                      .join(", ")}
                    data-setup-group={group.name}
                    control={
                      <Switch
                        checked={group.lines.every(on)}
                        onCheckedChange={(next) =>
                          dispatch({
                            type: "turnGroup",
                            names: group.lines.map((line) => line.name),
                            on: next,
                          })
                        }
                      />
                    }
                  />
                ))}
              </SettingsGroup>
            )}
      </div>
    </Dialog>
  )
}

export default SetupSheet
