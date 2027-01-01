import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import { Switch } from "@nessa-ui/react/switch"
import { DialogAlert } from "../../ui/dialog-alert"
import { appName } from "../model/app-name"
import { groupWords, sheetLayout, type AskLine } from "../model/ask-words"
import {
  canSetUp,
  trustWords,
  type SheetEvent,
  type SheetState,
} from "../model/setup-sheet"
import { AskRow, CriticalAsks } from "./ask-cards"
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
  const layout = sheetLayout(state.asks, state.apart)
  const settable = canSetUp(state)
  const name = appName(state.appId)
  const on = (line: AskLine) => !state.off.includes(line.name)
  const row = (line: AskLine, data: Readonly<Record<string, string>> = {}) => (
    <AskRow
      key={line.name}
      line={line}
      on={on(line)}
      onTurn={(next) => dispatch({ type: "turn", name: line.name, on: next })}
      data-setup-ask={line.name}
      {...data}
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
            onClick={() => dispatch({ type: "cancel" })}
            data-setup-cancel=""
          >
            Cancel
          </Button>
          <Button
            variant="inverse"
            size="30"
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
        <CriticalAsks lines={layout.critical} disabled={!settable}>
          {(line) => row(line, { "data-setup-critical": line.name })}
        </CriticalAsks>
        {layout.normal.kind === "flat"
          ? layout.normal.lines.length > 0 && (
              <SettingsGroup title="It can" disabled={!settable}>
                {layout.normal.lines.map((line) => row(line))}
              </SettingsGroup>
            )
          : layout.normal.groups.length > 0 && (
              <SettingsGroup title="It can" disabled={!settable}>
                {layout.normal.groups.map((group) =>
                  group.lines.length === 1 ? (
                    group.lines.map((line) => row(line))
                  ) : (
                    <SettingsRow
                      key={group.name}
                      label={group.name}
                      detail={groupWords(group.lines)}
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
                  ),
                )}
              </SettingsGroup>
            )}
        <LentTools
          title="Every chat’s agent can"
          tools={state.tools.filter((tool) => tool.everywhere)}
          disabled={!settable}
        />
        <LentTools
          title="A chat’s agent can"
          tools={state.tools.filter((tool) => !tool.everywhere)}
          disabled={!settable}
        />
      </div>
    </Dialog>
  )
}

function LentTools({
  title,
  tools,
  disabled,
}: {
  title: string
  tools: Extract<SheetState, { kind: "open" }>["tools"]
  disabled: boolean
}) {
  if (tools.length === 0) return null
  return (
    <SettingsGroup title={title} disabled={disabled}>
      {tools.map((tool) => (
        <SettingsRow
          key={tool.name}
          label={tool.description}
          detail={<code>{tool.name}</code>}
          data-setup-tool={tool.name}
        />
      ))}
    </SettingsGroup>
  )
}

export default SetupSheet
