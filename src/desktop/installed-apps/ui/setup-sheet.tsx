import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import { Switch } from "@nessa-ui/react/switch"
import { DialogAlert } from "../../ui/dialog-alert"
import { appName } from "../model/app-name"
import {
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
}: {
  state: SheetState
  dispatch: (event: SheetEvent) => void
}) {
  if (state.kind !== "open") return null
  const layout = sheetLayout(state.asks)
  const blocked = state.trust === "blocked"
  const settable = canSetUp(state)
  const name = appName(state.appId)
  const row = (line: AskLine, detail?: string) => (
    <SettingsRow
      key={line.name}
      label={line.facts.label}
      detail={detail}
      data-setup-ask={line.name}
      control={
        <Switch
          checked={!state.off.includes(line.name)}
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
      title={`Set up ${name}`}
      description={<span data-setup-trust={state.trust}>{trustWords(state.trust)}</span>}
      className="setup-sheet"
      data-setup-sheet={state.appId}
      data-setup-digest={state.digest}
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
            Set up
          </Button>
        </>
      }
    >
      <div className="setup-sheet-body">
        {blocked && (
          <DialogAlert data-setup-refused="blocked">
            Your team blocked this app, so it can’t be set up here.
          </DialogAlert>
        )}
        {!blocked && state.unknown.length > 0 && (
          <DialogAlert data-setup-refused="unknown">
            {name} asks for something this version of Nessa doesn’t know. Update Nessa to
            set it up.
          </DialogAlert>
        )}
        <fieldset className="setup-sheet-asks" disabled={!settable}>
          {state.place === "sidebar" && (
            <SettingsGroup>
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
            <SettingsGroup
              title="Only if you trust where it came from"
              className="setup-sheet-critical"
            >
              {layout.critical.map((line) => (
                <div
                  key={line.name}
                  className="setup-sheet-critical-row"
                  data-setup-critical={line.name}
                >
                  {row(line)}
                </div>
              ))}
            </SettingsGroup>
          )}
          {layout.normal.kind === "flat"
            ? layout.normal.lines.length > 0 && (
                <SettingsGroup title="It can">
                  {layout.normal.lines.map((line) => row(line))}
                </SettingsGroup>
              )
            : layout.normal.groups.map((group) => (
                <SettingsGroup key={group.name} title={group.name}>
                  {group.lines.map((line) => row(line))}
                </SettingsGroup>
              ))}
        </fieldset>
      </div>
    </Dialog>
  )
}
