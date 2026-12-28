import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { useContext, useEffect, useId, useRef, useState } from "react"
import type {
  TerminalResumeRule,
  TerminalsSetResumeSettingsParams,
  TerminalResumeState,
} from "@nessa/client/internal"
import type { TerminalResumeGateway } from "../adapters/terminal-resume-gateway"
import { DialogAlert } from "../../ui/dialog-alert"
import { setting } from "../model/settings-catalogue"
import {
  describeRule,
  draftRule,
  refusalMessage,
  RuleRefused,
  savedProgramDetail,
  type RuleDraft,
} from "../model/terminal-resume"
import { Choice, Group, ItemRow, RowAction, Toggle } from "./settings-controls"
import { ConnectNote } from "./connect-note"
import { TerminalResumeContext } from "./settings-wiring"

type Phase =
  | { readonly kind: "reading" }
  | { readonly kind: "unread" }
  | {
      readonly kind: "ready"
      readonly state: TerminalResumeState
      readonly saving: boolean
    }

const actions = [
  { id: "allow", label: "Allow" },
  { id: "never", label: "Never" },
] as const

const fields = [
  { part: "program", label: "Program", placeholder: "nvim, or /path/to/program" },
  { part: "folder", label: "Only in folder", placeholder: "Any folder" },
  { part: "args", label: "Only with arguments", placeholder: "Any arguments" },
] as const

const emptyDraft: RuleDraft = { program: "", folder: "", args: "", action: "allow" }

export function TerminalResumeRows() {
  const gateway = useContext(TerminalResumeContext)
  const [phase, setPhase] = useState<Phase>({ kind: "reading" })
  const [failed, setFailed] = useState(false)
  const [retry, setRetry] = useState(0)
  const [draft, setDraft] = useState<RuleDraft>(emptyDraft)
  const [problem, setProblem] = useState("")
  const [adding, setAdding] = useState(false)
  const formId = useId()
  const program = useRef<HTMLInputElement>(null)
  const revision = useRef(0)
  useEffect(() => {
    if (!gateway) return
    const current = ++revision.current
    setPhase({ kind: "reading" })
    gateway.read().then(
      (state) => {
        if (current === revision.current)
          setPhase({ kind: "ready", state, saving: false })
      },
      () => {
        if (current === revision.current) setPhase({ kind: "unread" })
      },
    )
    return () => {
      revision.current += 1
    }
  }, [gateway, retry])

  const change = (
    send: (gateway: TerminalResumeGateway) => Promise<TerminalResumeState>,
    shown: TerminalResumeState,
    kept?: () => void,
  ) => {
    if (!gateway || phase.kind !== "ready" || phase.saving) return
    const before = phase.state
    const current = ++revision.current
    setFailed(false)
    setPhase({ kind: "ready", state: shown, saving: true })
    send(gateway).then(
      (state) => {
        if (current !== revision.current) return
        setPhase({ kind: "ready", state, saving: false })
        kept?.()
      },
      (cause: unknown) => {
        if (current !== revision.current) return
        if (cause instanceof RuleRefused) {
          setPhase({ kind: "ready", state: before, saving: false })
          setProblem(refusalMessage(cause.part))
          return
        }
        setAdding(false)
        setFailed(true)
        setRetry((value) => value + 1)
      },
    )
  }
  const save = (settings: TerminalsSetResumeSettingsParams, kept?: () => void) => {
    if (phase.kind !== "ready") return
    setProblem("")
    change((each) => each.set(settings), { ...phase.state, settings }, kept)
  }
  const forget = (terminalId: string) => {
    if (phase.kind !== "ready") return
    change((each) => each.forget(terminalId), {
      ...phase.state,
      saved: phase.state.saved.filter((saved) => saved.terminalId !== terminalId),
    })
  }

  const ready = !!gateway && phase.kind === "ready"
  const state = phase.kind === "ready" ? phase.state : undefined
  const busy = phase.kind === "ready" && phase.saving
  const settings = state?.settings
  const on = settings?.enabled ?? false
  const rules = settings?.rules ?? []
  const status = gateway && phase.kind === "reading" ? "Loading…" : undefined
  const toggle = setting("terminal-resume")
  const programs = setting("terminal-resume-programs")
  const kept = setting("terminal-resume-kept")

  const add = () => {
    if (!settings) return
    save({ ...settings, rules: [...settings.rules, draftRule(draft)] }, () =>
      setAdding(false),
    )
  }
  const open = () => {
    setDraft(emptyDraft)
    setProblem("")
    setAdding(true)
  }
  const close = () => {
    if (busy) return
    setProblem("")
    setAdding(false)
  }
  const decide = (at: number, action: TerminalResumeRule["action"]) => {
    if (!settings) return
    save({
      ...settings,
      rules: settings.rules.map((rule, index) =>
        index === at ? { ...rule, action } : rule,
      ),
    })
  }
  const remove = (at: number) => {
    if (!settings) return
    save({ ...settings, rules: settings.rules.filter((_, index) => index !== at) })
  }

  return (
    <>
      {gateway ? null : <ConnectNote />}
      <Group>
        <ItemRow
          label={toggle.label}
          detail={status ?? toggle.detail}
          setting="terminal-resume"
          unavailable={!ready}
          data-terminal-resume={settings ? String(settings.enabled) : undefined}
          control={
            <Toggle
              checked={on}
              disabled={busy}
              onChange={(next) => settings && save({ ...settings, enabled: next })}
            />
          }
        />
      </Group>
      <Group
        title={programs.label}
        note="Matches Allow and not Never rules, by program name or path."
      >
        {rules.length === 0 && <ItemRow label="No programs yet" unavailable={!ready} />}
        {rules.map((rule: TerminalResumeRule, at) => (
          <ItemRow
            key={`${at}:${rule.program}:${rule.folder ?? ""}:${(rule.args ?? []).join(" ")}`}
            label={<code className="settings-terminal-program">{rule.program}</code>}
            detail={describeRule(rule)}
            unavailable={!ready}
            data-terminal-resume-rule={rule.program}
            data-terminal-resume-action={rule.action}
            control={
              <span className="settings-row-actions" data-paired-actions="">
                <Choice
                  label={`Rule for ${rule.program}`}
                  value={rule.action}
                  options={actions}
                  disabled={busy}
                  data-terminal-resume-choice=""
                  onChange={(action) => decide(at, action)}
                />
                <RowAction disabled={busy} onClick={() => remove(at)}>
                  Remove
                </RowAction>
              </span>
            }
          />
        ))}
        <ItemRow
          label="Add a program"
          setting="terminal-resume-programs"
          unavailable={!ready}
          data-terminal-resume-add=""
          control={
            <RowAction disabled={busy} onClick={open} data-terminal-resume-open="">
              Add…
            </RowAction>
          }
        />
        {problem && !adding ? (
          <p role="alert" className="settings-boat-note">
            {problem}
          </p>
        ) : null}
      </Group>
      <Group
        title={kept.label}
        note={
          state?.more ? `${kept.detail} Older kept programs are hidden.` : kept.detail
        }
      >
        {(state?.saved.length ?? 0) === 0 && (
          <ItemRow
            label="Nothing kept"
            className="settings-row-quiet"
            unavailable={!ready}
          />
        )}
        {state?.saved.map((saved) => (
          <ItemRow
            key={saved.terminalId}
            label={saved.title}
            detail={savedProgramDetail(saved)}
            unavailable={!ready}
            data-terminal-resume-kept={saved.terminalId}
            data-terminal-resume-comes-back={String(saved.comesBack)}
            control={
              <RowAction disabled={busy} onClick={() => forget(saved.terminalId)}>
                Forget
              </RowAction>
            }
          />
        ))}
      </Group>
      <Dialog
        open={adding}
        size="md"
        title="Add a program"
        initialFocus={program}
        onOpenChange={close}
        className="settings-mcp-dialog"
        data-terminal-resume-dialog=""
        footer={
          <>
            <Button type="button" variant="tinted" disabled={busy} onClick={close}>
              Cancel
            </Button>
            <Button
              type="submit"
              form={formId}
              disabled={busy || draft.program.trim() === ""}
              data-terminal-resume-add-button=""
            >
              Add
            </Button>
          </>
        }
      >
        <form
          id={formId}
          noValidate
          className="settings-form"
          onSubmit={(event) => {
            event.preventDefault()
            if (!busy && draft.program.trim() !== "") add()
          }}
        >
          {problem ? <DialogAlert id={`${formId}-problem`}>{problem}</DialogAlert> : null}
          <div className="settings-form-section">
            {fields.map(({ part, label, placeholder }) => (
              <div key={part} className="settings-field">
                <label htmlFor={`${formId}-${part}`}>{label}</label>
                <input
                  ref={part === "program" ? program : undefined}
                  id={`${formId}-${part}`}
                  type="text"
                  className="settings-input"
                  placeholder={placeholder}
                  autoComplete="off"
                  spellCheck={false}
                  aria-invalid={problem && part === "program" ? true : undefined}
                  aria-describedby={
                    problem && part === "program" ? `${formId}-problem` : undefined
                  }
                  data-terminal-resume-field={part}
                  value={draft[part]}
                  onChange={(event) => {
                    setDraft({ ...draft, [part]: event.target.value })
                    setProblem("")
                  }}
                />
              </div>
            ))}
          </div>
        </form>
      </Dialog>
      {(phase.kind === "unread" || failed) && gateway && (
        <p role="alert" className="settings-boat-note">
          {failed ? "Couldn’t confirm the change." : "Couldn’t read this."}{" "}
          {phase.kind === "unread" && (
            <button
              className="settings-button"
              type="button"
              onClick={() => setRetry((value) => value + 1)}
            >
              Reload
            </button>
          )}
        </p>
      )}
    </>
  )
}
