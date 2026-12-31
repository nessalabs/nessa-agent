import {
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
  type KeyboardEvent,
  type DragEvent,
  type ClipboardEvent,
} from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import type { McpServersGateway } from "../adapters/mcp-servers-gateway"
import {
  canInspect,
  canRemoveByName,
  canWrite,
  commandLine,
  editedServer,
  endsWithLineBreak,
  formReady,
  groupsOf,
  sharesName,
  hasLineBreak,
  lineBreaks,
  linesOf,
  namesKept,
  valuesWaiting,
  rowDetail,
  sentences,
  serverLabel,
  serverPlace,
  sharedRowDetail,
  type FormField,
  type InspectedTool,
  type ListedServer,
  type McpServersEvent,
  type McpServersState,
  type ServerForm,
  type ServerGroup,
  type VariableRow,
} from "../model/mcp-servers"
import { SkeletonBar } from "../../ui/skeleton"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon } from "../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
} from "../../ui/menu"
import {
  ItemRow,
  PendingAction,
  Segmented,
  SettingGroup,
  Toggle,
} from "./settings-controls"
import { McpServersContext } from "./settings-wiring"
import { serverIcons, useMcpServers, type McpServersDispatch } from "./use-mcp-servers"
import { composing } from "../../../dom/composing"

export function IntegrationsTab() {
  const { gateway } = useContext(McpServersContext)
  if (!gateway)
    return (
      <SettingGroup id="mcp-servers" pending>
        <div className="settings-empty">
          <DesktopIcon name="connections" />
          <p>{sentences.empty}</p>
          <PendingAction>Add server…</PendingAction>
        </div>
      </SettingGroup>
    )
  return <ManagedServers gateway={gateway} />
}

type Dispatch = McpServersDispatch

export interface FocusTarget {
  readonly action: "more" | "add" | "removeByName"
  readonly server?: string
}

export function focusAfter(
  previous: McpServersState,
  next: McpServersState,
): readonly FocusTarget[] | null {
  const add: FocusTarget = { action: "add" }
  if (previous.form && !next.form)
    return previous.form.editing === undefined
      ? [add]
      : [
          { action: "more", server: previous.form.name },
          { action: "more", server: previous.form.editing },
          add,
        ]
  if (previous.confirming !== null && next.confirming === null)
    return [
      { action: "more", server: previous.confirming.name },
      { action: "removeByName" },
      add,
    ]
  if (previous.inspection && !next.inspection)
    return [{ action: "more", server: previous.inspection.name }, add]
  return null
}

function buttonFor(container: HTMLElement, target: FocusTarget) {
  const scope =
    target.server === undefined
      ? container
      : [...container.querySelectorAll("[data-mcp-server], [data-mcp-group]")].find(
          (row) =>
            (row.getAttribute("data-mcp-server") ??
              row.getAttribute("data-mcp-group")) === target.server,
        )
  return scope?.querySelector<HTMLButtonElement | HTMLInputElement>(
    `[data-mcp-action="${target.action}"]`,
  )
}

function useFocusReturn(state: McpServersState) {
  const container = useRef<HTMLDivElement>(null)
  const previous = useRef(state)
  const returning = useRef<readonly FocusTarget[] | null>(null)
  const last = useRef<readonly FocusTarget[] | null>(null)
  const place = useRef((targets: readonly FocusTarget[]): "placed" | "waiting" => {
    const tab = container.current
    if (!tab) return "placed"
    const active = document.activeElement
    if (active && !tab.contains(active) && !active.contains(tab)) return "placed"
    for (const target of targets) {
      const button = buttonFor(tab, target)
      if (!button) continue
      if (button.disabled) return "waiting"
      button.focus()
      break
    }
    return "placed"
  }).current
  useEffect(() => {
    const after = focusAfter(previous.current, state)
    previous.current = state
    if (after) returning.current = last.current = after
    const targets = returning.current
    if (targets && place(targets) === "placed") returning.current = null
  })
  const fallback = useRef(() => {
    const targets = returning.current ?? last.current
    if (targets && place(targets) === "placed") returning.current = null
  }).current
  return { container, fallback }
}

function ManagedServers({ gateway }: { gateway: McpServersGateway }) {
  const { state, dispatch } = useMcpServers(gateway)
  const { container, fallback } = useFocusReturn(state)
  const phase =
    state.access === "notAdmin"
      ? "not-admin"
      : state.list.phase === "listed"
        ? "listed"
        : state.list.phase === "notConfigured"
          ? "not-configured"
          : state.list.phase === "failed"
            ? "failed"
            : state.list.phase === "tooLarge"
              ? "too-large"
              : "loading"
  return (
    <div
      ref={container}
      className="settings-servers"
      data-mcp-servers={phase}
      data-connection={state.connection}
      aria-busy={state.pending !== null || undefined}
    >
      <SettingGroup id="mcp-servers">
        <ServersCard state={state} dispatch={dispatch} />
      </SettingGroup>
      {state.form && state.access === "admin" ? (
        <FormDialog
          state={state}
          form={state.form}
          dispatch={dispatch}
          onReturnFocus={fallback}
        />
      ) : null}
      {state.confirming && state.access === "admin" && state.list.phase === "listed" ? (
        <RemoveDialog
          state={state}
          name={state.confirming.name}
          dispatch={dispatch}
          onReturnFocus={fallback}
        />
      ) : null}
      {state.inspection && state.access === "admin" ? (
        <InspectionDialog state={state} dispatch={dispatch} onReturnFocus={fallback} />
      ) : null}
    </div>
  )
}

function Notices({ state }: { state: McpServersState }) {
  return (
    <div className="settings-notices" role="status" data-mcp-notices>
      {state.connection === "unreachable" ? (
        <p className="settings-notice" data-mcp-unreachable>
          {sentences.unreachable}
        </p>
      ) : null}
      {state.notice ? (
        <p className="settings-notice" data-mcp-notice>
          {state.notice.text}
        </p>
      ) : null}
    </div>
  )
}

function ServersCard({
  state,
  dispatch,
}: {
  state: McpServersState
  dispatch: Dispatch
}) {
  if (state.access === "notAdmin")
    return (
      <div className="settings-empty">
        <DesktopIcon name="privacy" />
        <p>{sentences.notAdmin}</p>
      </div>
    )
  return (
    <>
      <Notices state={state} />
      <ServersBody state={state} dispatch={dispatch} />
    </>
  )
}

function ServersBody({
  state,
  dispatch,
}: {
  state: McpServersState
  dispatch: Dispatch
}) {
  const list = state.list
  if (list.phase === "notConfigured")
    return (
      <>
        <div className="settings-empty">
          <DesktopIcon name="connections" />
          <p>{sentences.notConfigured}</p>
        </div>
      </>
    )
  if (list.phase === "failed")
    return (
      <>
        <div className="settings-empty">
          <button
            type="button"
            className="settings-button"
            disabled={state.connection !== "connected" || state.pending !== null}
            onClick={() => dispatch({ type: "retry" })}
          >
            Try again
          </button>
        </div>
      </>
    )
  if (list.phase === "tooLarge")
    return <TooLargeBody state={state} list={list} dispatch={dispatch} />
  const writable = canWrite(state) && state.form === null
  const add = (
    <button
      type="button"
      className="settings-server-add-button"
      data-mcp-action="add"
      disabled={!writable}
      onClick={() => dispatch({ type: "add" })}
    >
      <span className="settings-tile" aria-hidden="true">
        <DesktopIcon name="add" />
      </span>
      Add server…
    </button>
  )
  if (list.phase === "loading")
    return (
      <>
        <div className="settings-skeleton" data-mcp-skeleton aria-hidden="true">
          <SkeletonBar />
        </div>
        <div className="settings-skeleton" data-mcp-skeleton aria-hidden="true">
          <SkeletonBar />
        </div>
        <div className="settings-servers-add">{add}</div>
      </>
    )
  const { groups, managed } = groupsOf(list)
  return (
    <>
      {groups.length === 0 ? (
        <div className="settings-empty" data-mcp-empty>
          <DesktopIcon name="connections" />
          <p>{sentences.empty}</p>
          {add}
        </div>
      ) : (
        <>
          {groups.map((group) =>
            group.rows.length === 1 ? (
              <ServerRow
                key={group.rows[0].id}
                server={group.rows[0].server}
                state={state}
                dispatch={dispatch}
              />
            ) : (
              <SharedGroup
                key={group.rows[0].id}
                group={group}
                state={state}
                dispatch={dispatch}
              />
            ),
          )}
        </>
      )}
      {managed.map((row) => (
        <ServerRow key={row.id} server={row.server} state={state} dispatch={dispatch} />
      ))}
      {groups.length === 0 ? null : <div className="settings-servers-add">{add}</div>}
    </>
  )
}

function TooLargeBody({
  state,
  list,
  dispatch,
}: {
  state: McpServersState
  list: Extract<McpServersState["list"], { phase: "tooLarge" }>
  dispatch: Dispatch
}) {
  const fieldId = useId()
  const textId = useId()
  const askId = useId()
  const cancel = useRef<HTMLButtonElement>(null)
  const confirming = state.confirming !== null
  const resting = state.connection !== "connected" || state.pending !== null
  useEffect(() => {
    if (confirming) cancel.current?.focus()
  }, [confirming])
  const onKeyDown = (event: KeyboardEvent) => {
    if (!confirming || event.key !== "Escape" || state.pending !== null) return
    event.preventDefault()
    event.stopPropagation()
    dispatch({ type: "cancelRemove" })
  }
  return (
    <ItemRow
      className="settings-server"
      data-mcp-too-large
      onKeyDown={onKeyDown}
      label={<span id={textId}>{sentences.listTooLarge}</span>}
      control={
        <span className="settings-server-actions">
          {confirming
            ? [
                <button
                  key="cancel"
                  ref={cancel}
                  type="button"
                  className="settings-button"
                  data-mcp-action="cancel"
                  aria-describedby={askId}
                  disabled={state.pending !== null}
                  onClick={() => dispatch({ type: "cancelRemove" })}
                >
                  Cancel
                </button>,
                <button
                  key="confirm"
                  type="button"
                  className="settings-button settings-button-danger"
                  data-mcp-action="confirm"
                  aria-describedby={askId}
                  disabled={!canRemoveByName(state)}
                  onClick={() => dispatch({ type: "confirmRemove" })}
                >
                  Remove
                </button>,
              ]
            : [
                <button
                  key="remove"
                  type="button"
                  className="settings-button"
                  data-mcp-action="remove"
                  disabled={!canRemoveByName(state)}
                  onClick={() => dispatch({ type: "askRemoveByName" })}
                >
                  Remove
                </button>,
              ]}
        </span>
      }
    >
      <div className="settings-field">
        <label htmlFor={fieldId}>Server name</label>
        <input
          id={fieldId}
          className="settings-input"
          data-mcp-action="removeByName"
          value={list.name}
          autoComplete="off"
          spellCheck={false}
          aria-describedby={textId}
          disabled={resting}
          onChange={(event) =>
            dispatch({ type: "changeRemoveName", name: event.target.value })
          }
        />
      </div>
      {state.confirming !== null ? (
        <p id={askId} className="settings-server-confirm" data-mcp-confirm>
          {sentences.removeByNameAsk(state.confirming.name)}
        </p>
      ) : null}
    </ItemRow>
  )
}

function ServerTile({ server }: { server: ListedServer }) {
  return (
    <span className="settings-tile" aria-hidden="true">
      <DesktopIcon name={serverIcons[serverPlace(server)]} />
    </span>
  )
}

function ServerMenu({
  server,
  state,
  dispatch,
}: {
  server: ListedServer
  state: McpServersState
  dispatch: Dispatch
}) {
  const writable = canWrite(state) && state.form === null
  return (
    <DropdownMenu modal={false}>
      <DropdownMenuTrigger asChild>
        <IconButton
          icon="moreHorizontal"
          label={`More for ${server.name}`}
          size="sm"
          disabled={!writable && !canInspect(state)}
          data-mcp-action="more"
        />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" data-mcp-menu={server.name}>
        <MenuItem
          data-mcp-action="edit"
          disabled={!writable}
          onSelect={() => dispatch({ type: "edit", name: server.name })}
        >
          <DesktopIcon name="edit" />
          Edit…
        </MenuItem>
        {server.remoteId ? (
          <>
            <MenuItem
              data-mcp-action="authorize"
              disabled={!writable}
              onSelect={() => dispatch({ type: "authorize", name: server.name })}
            >
              <DesktopIcon name="access" />
              Authorize
            </MenuItem>
            <MenuItem
              data-mcp-action="revoke"
              disabled={!writable}
              onSelect={() => dispatch({ type: "revoke", name: server.name })}
            >
              <DesktopIcon name="disconnect" />
              Revoke
            </MenuItem>
          </>
        ) : null}
        <MenuItem
          data-mcp-action="inspect"
          disabled={!canInspect(state)}
          onSelect={() => dispatch({ type: "inspect", name: server.name })}
        >
          <DesktopIcon name="search" />
          Show tools…
        </MenuItem>
        <MenuSeparator />
        <MenuItem
          variant="destructive"
          data-mcp-action="remove"
          disabled={!writable}
          onSelect={() => dispatch({ type: "askRemove", name: server.name })}
        >
          <DesktopIcon name="delete" />
          Remove…
        </MenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

function ServerRow({
  server,
  state,
  dispatch,
}: {
  server: ListedServer
  state: McpServersState
  dispatch: Dispatch
}) {
  const writable = canWrite(state) && state.form === null
  const consent = state.consent?.name === server.name ? state.consent : null
  return (
    <ItemRow
      className="settings-server"
      data-mcp-server={server.name}
      data-managed={server.managed || undefined}
      leading={<ServerTile server={server} />}
      label={serverLabel(server)}
      detail={rowDetail(server)}
      control={
        <span className="settings-server-actions">
          {[
            <Toggle
              key="switch"
              checked={server.enabled}
              label={serverLabel(server)}
              disabled={server.managed || !writable}
              onChange={() => dispatch({ type: "toggle", name: server.name })}
            />,
            server.managed ? (
              <span key="more" className="settings-server-actions-space" />
            ) : (
              <ServerMenu key="more" server={server} state={state} dispatch={dispatch} />
            ),
          ]}
        </span>
      }
    >
      {consent ? (
        <a href={consent.url} data-mcp-consent>
          {sentences.pendingConsent}
        </a>
      ) : undefined}
    </ItemRow>
  )
}

function SharedGroup({
  group,
  state,
  dispatch,
}: {
  group: ServerGroup
  state: McpServersState
  dispatch: Dispatch
}) {
  const writable = canWrite(state) && state.form === null
  return (
    <ItemRow
      className="settings-server settings-server-group"
      data-mcp-group={group.name}
      leading={<ServerTile server={group.rows[0].server} />}
      label={group.name}
      detail={<span data-mcp-shared>{sentences.nameShared(group.rows.length)}</span>}
      control={
        <span className="settings-server-actions">
          <DropdownMenu modal={false}>
            <DropdownMenuTrigger asChild>
              <IconButton
                icon="moreHorizontal"
                label={`More for ${group.name}`}
                size="sm"
                disabled={!writable}
                data-mcp-action="more"
              />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" data-mcp-menu={group.name}>
              <MenuItem
                variant="destructive"
                data-mcp-action="removeFirst"
                disabled={!writable}
                onSelect={() => dispatch({ type: "askRemove", name: group.name })}
              >
                <DesktopIcon name="delete" />
                {sentences.removeFirst(group.name)}…
              </MenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </span>
      }
    >
      <ul className="settings-server-shared">
        {group.rows.map(({ id, server }) => (
          <li key={id} data-mcp-shared-row>
            <code className="settings-server-command">
              {commandLine(server.command, server.args)}
            </code>
            <small>{sharedRowDetail(server)}</small>
          </li>
        ))}
      </ul>
    </ItemRow>
  )
}

function keepEscape(event: KeyboardEvent) {
  if (event.key === "Escape") event.stopPropagation()
}

function RemoveDialog({
  state,
  name,
  dispatch,
  onReturnFocus,
}: {
  state: McpServersState
  name: string
  dispatch: Dispatch
  onReturnFocus: () => void
}) {
  const busy = state.pending !== null
  const first =
    state.list.phase === "listed" && sharesName(state, name)
      ? groupsOf(state.list).groups.find((group) => group.name === name)?.rows[0]
      : undefined
  return (
    <Dialog
      open
      size="sm"
      title={first ? `${sentences.removeFirst(name)}?` : sentences.removeTitle(name)}
      description={
        first
          ? sentences.removeFirstAsk(
              name,
              commandLine(first.server.command, first.server.args),
            )
          : sentences.removeAsk
      }
      showCloseButton={false}
      onReturnFocus={onReturnFocus}
      onOpenChange={(open) => {
        if (!open && !busy) dispatch({ type: "cancelRemove" })
      }}
      onKeyDown={keepEscape}
      data-mcp-confirm={name}
      footer={
        <>
          <Button
            variant="tinted"
            data-mcp-action="cancel"
            disabled={busy}
            onClick={() => dispatch({ type: "cancelRemove" })}
          >
            Cancel
          </Button>
          <Button
            variant="destructive"
            data-mcp-action="confirm"
            disabled={!canWrite(state)}
            onClick={() => dispatch({ type: "confirmRemove" })}
          >
            Remove
          </Button>
        </>
      }
    />
  )
}

function FieldProblem({
  form,
  field,
  id,
}: {
  form: ServerForm
  field: FormField
  id: string
}) {
  return (
    <p id={id} className="settings-field-problem" role="alert" data-mcp-problem={field}>
      {form.problem?.field === field ? form.problem.text : null}
    </p>
  )
}

function FormDialog({
  state,
  form,
  dispatch,
  onReturnFocus,
}: {
  state: McpServersState
  form: ServerForm
  dispatch: Dispatch
  onReturnFocus: () => void
}) {
  const ids = {
    name: useId(),
    command: useId(),
    args: useId(),
    values: useId(),
    url: useId(),
  }
  const problems = {
    form: useId(),
    name: useId(),
    command: useId(),
    args: useId(),
    env: useId(),
    url: useId(),
  } satisfies Record<FormField, string>
  const first = useRef<HTMLInputElement>(null)
  const section = useRef<HTMLFieldSetElement>(null)
  const focusNext = useRef<string | null>(null)
  const busy = state.pending !== null
  useEffect(() => {
    const selector = focusNext.current
    if (selector === null) return
    focusNext.current = null
    section.current?.querySelector<HTMLElement>(selector)?.focus()
  })
  const nextKey = state.rows + 1
  const argumentField = (key: number) => `[data-mcp-argument-key="${key}"] textarea`
  const variableField = (key: number) => `[data-mcp-variable-key="${key}"] input`
  const addArgument = (after?: number) => {
    focusNext.current = argumentField(nextKey)
    dispatch({ type: "addArgument", after })
  }
  const onArgumentKeyDown = (event: KeyboardEvent, key: number) => {
    if (event.key !== "Enter" || event.shiftKey || event.altKey) return
    if (event.metaKey || event.ctrlKey || composing(event)) return
    event.preventDefault()
    addArgument(key)
  }
  const removeArgument = (at: number) => {
    const following = form.args[at + 1]
    focusNext.current = following
      ? argumentField(following.key)
      : '[data-mcp-action="add-argument"]'
    dispatch({ type: "removeArgument", key: form.args[at].key })
  }
  const removeVariable = (at: number) => {
    const following = form.env[at + 1]
    focusNext.current = following
      ? variableField(following.key)
      : '[data-mcp-action="add-variable"]'
    dispatch({ type: "removeVariable", key: form.env[at].key })
  }
  const change = (patch: Extract<McpServersEvent, { type: "change" }>["patch"]) =>
    dispatch({ type: "change", patch })
  const described = (field: FormField) =>
    form.problem?.field === field ? problems[field] : undefined
  const listed = editedServer(state)
  const waiting = valuesWaiting(form, listed)
  const keepable = namesKept(form, listed)
  const adding = form.editing === undefined
  return (
    <Dialog
      open
      size="lg"
      title={adding ? "Add server" : form.editing}
      description={
        adding ? undefined : form.kind === "remote" ? "Remote server" : "Local server"
      }
      initialFocus={first}
      onReturnFocus={onReturnFocus}
      onOpenChange={(open) => {
        if (!open && !busy) dispatch({ type: "cancelForm" })
      }}
      onKeyDown={keepEscape}
      className="settings-mcp-dialog"
      data-mcp-form={form.editing ?? ""}
      footer={
        <>
          <Button
            variant="tinted"
            data-mcp-action="cancel"
            disabled={busy}
            onClick={() => dispatch({ type: "cancelForm" })}
          >
            Cancel
          </Button>
          <Button
            data-mcp-action="save"
            disabled={!formReady(form, listed) || !canWrite(state)}
            onClick={() => dispatch({ type: "save" })}
          >
            Save
          </Button>
        </>
      }
    >
      <fieldset
        ref={section}
        className="settings-form"
        disabled={busy}
        aria-describedby={described("form")}
      >
        <FieldProblem form={form} field="form" id={problems.form} />
        <SettingsGroup surface="flat">
          <SettingsRow
            label={<label htmlFor={ids.name}>Name</label>}
            control={
              <input
                ref={first}
                id={ids.name}
                className="settings-input settings-form-short"
                value={form.name}
                autoComplete="off"
                spellCheck={false}
                aria-invalid={form.problem?.field === "name" || undefined}
                aria-describedby={described("name")}
                onChange={(event) => change({ name: event.target.value })}
              />
            }
          >
            <FieldProblem form={form} field="name" id={problems.name} />
          </SettingsRow>
          {adding ? (
            <SettingsRow
              label="Runs"
              control={
                <Segmented
                  label="Server kind"
                  value={form.kind}
                  onChange={(kind) => change({ kind })}
                  options={[
                    { id: "stdio", label: "As a command" },
                    { id: "remote", label: "At a URL" },
                  ]}
                />
              }
            />
          ) : null}
          {form.kind === "remote" ? (
            <SettingsRow
              label={<label htmlFor={ids.url}>URL</label>}
              control={
                <input
                  id={ids.url}
                  className="settings-input settings-form-short"
                  data-mcp-field="url"
                  value={form.url}
                  autoComplete="off"
                  spellCheck={false}
                  aria-invalid={form.problem?.field === "url" || undefined}
                  aria-describedby={described("url")}
                  onChange={(event) => change({ url: event.target.value })}
                />
              }
            >
              <FieldProblem form={form} field="url" id={problems.url} />
            </SettingsRow>
          ) : null}
          {form.kind === "stdio" && !adding ? (
            <CommandRow
              form={form}
              problemId={problems.command}
              argsProblemId={problems.args}
            />
          ) : null}
        </SettingsGroup>
        {form.kind === "stdio" && adding ? (
          <section className="settings-form-section">
            <div className="settings-field">
              <label htmlFor={ids.command}>Command</label>
              <textarea
                id={ids.command}
                className="settings-input settings-input-mono settings-input-wrapped"
                data-mcp-field="command"
                rows={1}
                value={form.command}
                autoComplete="off"
                spellCheck={false}
                aria-invalid={form.problem?.field === "command" || undefined}
                aria-describedby={described("command")}
                onChange={(event) => change({ command: event.target.value })}
              />
              <FieldProblem form={form} field="command" id={problems.command} />
            </div>
            <div className="settings-field" role="group" aria-labelledby={ids.args}>
              <span id={ids.args} className="settings-field-label">
                Arguments
              </span>
              {form.args.map((row, at) => (
                <ArgumentField
                  key={row.key}
                  at={at}
                  value={row.value}
                  rowKey={row.key}
                  invalid={form.problem?.field === "args"}
                  problemId={described("args")}
                  onKeyDown={(event) => onArgumentKeyDown(event, row.key)}
                  onChange={(value) =>
                    dispatch({ type: "changeArgument", key: row.key, value })
                  }
                  onRemove={() => removeArgument(at)}
                />
              ))}
              <div>
                <Button
                  variant="ghost"
                  size="sm"
                  data-mcp-action="add-argument"
                  onClick={() => addArgument()}
                >
                  <DesktopIcon name="add" />
                  Add argument
                </Button>
              </div>
              <FieldProblem form={form} field="args" id={problems.args} />
            </div>
          </section>
        ) : null}
        {form.kind === "stdio" ? (
          <section className="settings-form-section">
            <h3 className="settings-field-label">Variables</h3>
            {form.env.length === 0 ? null : (
              <div className="settings-variables">
                {form.env.map((row, at) => (
                  <div
                    className="settings-variable"
                    key={row.key}
                    data-mcp-variable={row.name}
                    data-mcp-variable-key={row.key}
                  >
                    <input
                      className="settings-input settings-input-mono"
                      aria-label="Variable name"
                      placeholder="NAME"
                      value={row.name}
                      readOnly={row.stored}
                      aria-describedby={described("env")}
                      autoComplete="off"
                      spellCheck={false}
                      onChange={(event) =>
                        dispatch({
                          type: "changeVariable",
                          key: row.key,
                          patch: { name: event.target.value },
                        })
                      }
                    />
                    <SecretField
                      secret={secretOf(row)}
                      askedAgain={waiting === "again"}
                      keepable={keepable}
                      describedBy={
                        [
                          described("env"),
                          row.stored && waiting !== null ? ids.values : undefined,
                        ]
                          .filter(Boolean)
                          .join(" ") || undefined
                      }
                      dispatch={dispatch}
                      focusAfter={(selector) => {
                        focusNext.current = `[data-mcp-variable-key="${row.key}"] ${selector}`
                      }}
                    />
                    <IconButton
                      icon="close"
                      size="sm"
                      label={`Remove ${row.name || "this variable"}`}
                      onClick={() => removeVariable(at)}
                    />
                  </div>
                ))}
              </div>
            )}
            <div>
              <Button
                variant="ghost"
                size="sm"
                data-mcp-action="add-variable"
                onClick={() => {
                  focusNext.current = variableField(nextKey)
                  dispatch({ type: "addVariable" })
                }}
              >
                <DesktopIcon name="add" />
                Add variable
              </Button>
            </div>
            <p
              id={ids.values}
              className="settings-field-note"
              aria-live="polite"
              data-mcp-values-needed
            >
              {waiting === "again"
                ? sentences.valuesAgain
                : waiting === "cleared"
                  ? sentences.valuesCleared
                  : null}
            </p>
            <FieldProblem form={form} field="env" id={problems.env} />
          </section>
        ) : null}
      </fieldset>
    </Dialog>
  )
}

function CommandRow({
  form,
  problemId,
  argsProblemId,
}: {
  form: ServerForm
  problemId: string
  argsProblemId: string
}) {
  const { openConfig } = useContext(McpServersContext)
  const [failed, setFailed] = useState<string | null>(null)
  const args = form.args.map((row) => row.value)
  const full = commandLine(form.command, args)
  const command = commandLine(form.command, args, true)
  return (
    <SettingsRow
      label="Command"
      detail={
        <>
          <code className="settings-server-command" data-mcp-command title={full}>
            {command}
          </code>
          {sentences.commandInConfig}
        </>
      }
      control={
        openConfig ? (
          <Button
            variant="tinted"
            size="sm"
            data-mcp-action="open-config"
            onClick={() => {
              setFailed(null)
              openConfig().catch((error: unknown) =>
                setFailed(error instanceof Error ? error.message : String(error)),
              )
            }}
          >
            {sentences.openConfig}
          </Button>
        ) : undefined
      }
    >
      <p
        id={problemId}
        className="settings-field-problem"
        role="alert"
        data-mcp-problem="command"
      >
        {form.problem?.field === "command" ? form.problem.text : failed}
      </p>
      <FieldProblem form={form} field="args" id={argsProblemId} />
    </SettingsRow>
  )
}

function ArgumentField({
  at,
  rowKey,
  value,
  invalid,
  problemId,
  onKeyDown,
  onChange,
  onRemove,
}: {
  at: number
  rowKey: number
  value: string
  invalid: boolean
  problemId: string | undefined
  onKeyDown: (event: KeyboardEvent) => void
  onChange: (value: string) => void
  onRemove: () => void
}) {
  const breaksId = useId()
  const breaks = lineBreaks(value)
  return (
    <div
      className="settings-argument"
      data-mcp-argument={at}
      data-mcp-argument-key={rowKey}
    >
      <div className="settings-argument-field">
        <textarea
          className="settings-input settings-input-mono settings-input-wrapped"
          rows={1}
          aria-label={`Argument ${at + 1}`}
          value={value}
          autoComplete="off"
          spellCheck={false}
          aria-invalid={invalid || undefined}
          aria-describedby={
            [problemId, breaks > 0 ? breaksId : undefined].filter(Boolean).join(" ") ||
            undefined
          }
          onKeyDown={onKeyDown}
          onChange={(event) => onChange(event.target.value)}
        />
        {breaks > 0 ? (
          <small id={breaksId} className="settings-field-note" data-mcp-argument-breaks>
            {sentences.argumentBreaks(breaks)}
          </small>
        ) : null}
      </div>
      <button
        type="button"
        className="settings-button"
        aria-label={`Remove argument ${at + 1}`}
        onClick={onRemove}
      >
        Remove
      </button>
    </div>
  )
}

interface Secret {
  readonly key: number
  readonly name: string
  readonly stored: boolean
  readonly edited: boolean
  readonly held: boolean
  readonly empty: boolean
  readonly lines: number
  readonly endsWithBreak: boolean
}

const secretOf = (row: VariableRow): Secret => ({
  key: row.key,
  name: row.name,
  stored: row.stored,
  edited: row.edited,
  held: row.held,
  empty: row.value === "",
  lines: row.held ? linesOf(row.value) : 0,
  endsWithBreak: row.held && endsWithLineBreak(row.value),
})

function SecretField({
  secret: row,
  askedAgain,
  keepable,
  describedBy,
  dispatch,
  focusAfter,
}: {
  secret: Secret
  askedAgain: boolean
  keepable: boolean
  describedBy: string | undefined
  dispatch: Dispatch
  focusAfter: (selector: string) => void
}) {
  const field = useRef<HTMLInputElement>(null)
  const replaceButton = useRef<HTMLButtonElement>(null)
  const [replacing, setReplacing] = useState(false)
  const swapped = useRef(false)
  useEffect(() => {
    if (!swapped.current) return
    swapped.current = false
    ;(replaceButton.current ?? field.current)?.focus()
  })
  const label = `Value of ${row.name || "the variable"}`
  const hold = (event: ClipboardEvent | DragEvent, text: string) => {
    if (!hasLineBreak(text)) return
    event.preventDefault()
    focusAfter('[data-mcp-action="clear-value"]')
    dispatch({ type: "pasteVariable", key: row.key, value: text })
  }
  const keep =
    row.stored && (row.edited || replacing) && keepable ? (
      <button
        type="button"
        className="settings-button"
        data-mcp-action="keep-value"
        onClick={() => {
          if (field.current) field.current.value = ""
          setReplacing(false)
          swapped.current = true
          dispatch({ type: "keepVariable", key: row.key })
        }}
      >
        {sentences.keepStored}
      </button>
    ) : null
  if (row.stored && !row.edited && !row.held && !askedAgain && !replacing)
    return (
      <span className="settings-secret-stored" data-mcp-secret-stored>
        <span>{sentences.storedValue}</span>
        <Button
          ref={replaceButton}
          variant="ghost"
          size="sm"
          data-mcp-action="replace-value"
          aria-label={`Replace the value of ${row.name}`}
          onClick={() => {
            swapped.current = true
            setReplacing(true)
          }}
        >
          Replace
        </Button>
      </span>
    )
  if (row.held)
    return (
      <div
        className="settings-secret-held"
        role="group"
        aria-label={label}
        aria-describedby={describedBy}
        data-mcp-secret-held
      >
        <span data-mcp-pasted>
          {sentences.pasted(row.lines)}
          {row.endsWithBreak ? `, ${sentences.endsWithBreak}` : null}
        </span>
        {row.endsWithBreak ? (
          <button
            type="button"
            className="settings-button"
            data-mcp-action="trim-value"
            onClick={() => {
              focusAfter(
                '[data-mcp-action="trim-value"], [data-mcp-action="clear-value"]',
              )
              dispatch({ type: "trimVariable", key: row.key })
            }}
          >
            {sentences.trimBreak}
          </button>
        ) : null}
        <button
          type="button"
          className="settings-button"
          data-mcp-action="clear-value"
          onClick={() => {
            focusAfter("[data-mcp-secret]")
            dispatch({ type: "clearVariable", key: row.key })
          }}
        >
          {sentences.clearPasted}
        </button>
        {keep}
      </div>
    )
  return (
    <>
      <input
        ref={field}
        type="password"
        className="settings-input settings-input-mono"
        aria-label={label}
        aria-describedby={describedBy}
        placeholder={
          row.stored
            ? row.edited
              ? row.empty
                ? keepable
                  ? sentences.storedValueCleared
                  : sentences.storedValueAgain
                : undefined
              : askedAgain
                ? sentences.storedValueAgain
                : sentences.storedValue
            : "Value"
        }
        autoComplete="new-password"
        autoCorrect="off"
        autoCapitalize="off"
        spellCheck={false}
        data-mcp-secret
        onPaste={(event) => hold(event, event.clipboardData.getData("text/plain"))}
        onDrop={(event) => hold(event, event.dataTransfer.getData("text/plain"))}
        onChange={(event) =>
          dispatch({
            type: "changeVariable",
            key: row.key,
            patch: { value: event.target.value },
          })
        }
      />
      {keep}
    </>
  )
}

function hints(tool: InspectedTool): string[] {
  return [
    ...(tool.readOnly === true ? ["read-only"] : []),
    ...(tool.destructive === true ? ["destructive"] : []),
  ]
}

function InspectionDialog({
  state,
  dispatch,
  onReturnFocus,
}: {
  state: McpServersState
  dispatch: Dispatch
  onReturnFocus: () => void
}) {
  const inspection = state.inspection
  if (!inspection) return null
  const running = inspection.phase === "running"
  const status =
    inspection.phase === "running"
      ? sentences.inspecting(inspection.name, state.limits.inspectDeadlineMs)
      : inspection.phase === "failed"
        ? inspection.text
        : inspection.result.cut === "stopping"
          ? sentences.cut.stopping
          : sentences.tools(inspection.result.tools.length)
  const cutNote =
    inspection.phase === "done" && inspection.result.cut !== "stopping"
      ? inspection.result.cut
      : undefined
  return (
    <Dialog
      open
      size="md"
      title={inspection.name}
      description={
        <span
          role="status"
          data-mcp-inspection-status
          data-mcp-inspection-failure={inspection.phase === "failed" || undefined}
        >
          {status}
        </span>
      }
      showCloseButton={!running}
      onReturnFocus={onReturnFocus}
      onOpenChange={(open) => {
        if (!open && !running) dispatch({ type: "closeInspection" })
      }}
      onKeyDown={keepEscape}
      className="settings-mcp-dialog"
      data-mcp-inspection={inspection.phase}
      footer={
        <Button
          data-mcp-action="close"
          disabled={running}
          onClick={() => dispatch({ type: "closeInspection" })}
        >
          Done
        </Button>
      }
    >
      {inspection.phase === "done" && inspection.result.tools.length > 0 ? (
        <SettingsGroup surface="flat" className="settings-tools">
          {inspection.result.tools.map((tool, at) => (
            <SettingsRow
              key={`${at}:${tool.name}`}
              data-mcp-tool={tool.name}
              label={<code>{tool.name}</code>}
              control={
                hints(tool).length > 0 || tool.ui ? (
                  <span className="settings-tool-badges">
                    {[
                      ...hints(tool).map((hint) => (
                        <span key={hint} className="settings-badge" data-badge={hint}>
                          {hint}
                        </span>
                      )),
                      ...(tool.ui
                        ? [
                            <span key="ui" className="settings-badge" data-badge="ui">
                              App
                            </span>,
                          ]
                        : []),
                    ]}
                  </span>
                ) : undefined
              }
            >
              {tool.ui ? (
                <dl className="settings-tool-ui">
                  <div>
                    <dt>App</dt>
                    <dd>
                      <code>{tool.ui.uri}</code>
                    </dd>
                  </div>
                  {tool.ui.csp.map((list) => (
                    <div key={list.name}>
                      <dt>{list.name}</dt>
                      <dd>{list.origins.join(", ")}</dd>
                    </div>
                  ))}
                  <div>
                    <dt>Permissions</dt>
                    <dd>
                      {tool.ui.permissions.length === 0
                        ? "None"
                        : tool.ui.permissions.join(", ")}
                    </dd>
                  </div>
                </dl>
              ) : null}
            </SettingsRow>
          ))}
        </SettingsGroup>
      ) : null}
      {cutNote ? (
        <p className="settings-inspection-note" data-mcp-cut={cutNote}>
          {sentences.cut[cutNote]}
        </p>
      ) : null}
    </Dialog>
  )
}
