import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Switch } from "@nessa-ui/react/switch"
import { useId } from "react"
import { appName } from "../model/app-name"
import {
  sheetLayout,
  trustWords,
  type AskLine,
  type SheetEvent,
  type SheetState,
} from "../model/setup-sheet"
import "./setup-sheet.css"

/**
 * The one ask an app makes (PLUGIN-004): its trust tag, the place it asks
 * for, what it may do as lines (grouped past five) and critical asks as red
 * cards. Every switch starts on; the person turns off what they do not want.
 */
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
  const name = appName(state.appId)
  const on = (line: AskLine) => !state.off.includes(line.name)
  const turn = (line: AskLine, next: boolean) =>
    dispatch({ type: "turn", name: line.name, on: next })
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
            disabled={blocked}
            onClick={() => dispatch({ type: "setUp" })}
            data-setup-accept=""
          >
            Set up
          </Button>
        </>
      }
    >
      <div className="setup-sheet-body">
        {state.place === "sidebar" && (
          <AskRow
            label="Show in the sidebar"
            detail="Beside Library and Projects. You can move it later."
            checked={state.placeOn}
            disabled={blocked}
            onChange={(next) => dispatch({ type: "turnPlace", on: next })}
            data={{ "data-setup-place": "sidebar" }}
          />
        )}
        {layout.normal.kind === "flat" ? (
          layout.normal.lines.length > 0 && (
            <section className="setup-sheet-group">
              {layout.normal.lines.map((line) => (
                <AskRow
                  key={line.name}
                  label={line.facts.label}
                  checked={on(line)}
                  disabled={blocked}
                  onChange={(next) => turn(line, next)}
                  data={{ "data-setup-ask": line.name }}
                />
              ))}
            </section>
          )
        ) : (
          layout.normal.groups.map((group) => (
            <section key={group.name} className="setup-sheet-group">
              <h3 className="setup-sheet-group-name">{group.name}</h3>
              {group.lines.map((line) => (
                <AskRow
                  key={line.name}
                  label={line.facts.label}
                  checked={on(line)}
                  disabled={blocked}
                  onChange={(next) => turn(line, next)}
                  data={{ "data-setup-ask": line.name }}
                />
              ))}
            </section>
          ))
        )}
        {layout.critical.map((line) => (
          <div key={line.name} className="setup-sheet-critical" data-setup-critical={line.name}>
            <AskRow
              label={line.facts.label}
              detail="Only allow this if you trust where the app came from."
              checked={on(line)}
              disabled={blocked}
              onChange={(next) => turn(line, next)}
              data={{ "data-setup-ask": line.name }}
            />
          </div>
        ))}
      </div>
    </Dialog>
  )
}

function AskRow({
  label,
  detail,
  checked,
  disabled,
  onChange,
  data,
}: {
  label: string
  detail?: string
  checked: boolean
  disabled: boolean
  onChange: (next: boolean) => void
  data: Readonly<Record<string, string>>
}) {
  const labelId = useId()
  return (
    <div className="setup-sheet-row" {...data}>
      <span className="setup-sheet-row-text">
        <span id={labelId} className="setup-sheet-row-label">
          {label}
        </span>
        {detail && <span className="setup-sheet-row-detail">{detail}</span>}
      </span>
      <Switch
        checked={checked}
        disabled={disabled}
        onCheckedChange={onChange}
        aria-labelledby={labelId}
      />
    </div>
  )
}
