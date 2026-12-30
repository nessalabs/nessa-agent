import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { useRef, useState } from "react"
import { MOST_COMMANDS } from "../model/generated/setup-limits"
import { setting } from "../model/settings-catalogue"
import {
  setupNames,
  writtenCommands,
  type RepositorySetup,
  type RepositorySetups,
} from "../model/worktree-setups"
import type { EnvironmentGateways } from "./environments-provider"
import { ItemRow, RowAction, SettingGroup, Toggle } from "./settings-controls"
import { useEnvironmentLists, type ListHere } from "./use-environment-lists"

const readSetups = (gateways: EnvironmentGateways) => gateways.worktreeSettings.setups()

type Patch = Partial<Pick<RepositorySetup, "commands" | "isOn">>

export function WorktreeSetupRows() {
  const { lists, areSeveral } = useEnvironmentLists(readSetups)
  if (lists.length === 0) return null
  const areNone = lists.every(
    ({ state }) => state.kind === "ready" && state.list.setups.length === 0,
  )
  return (
    <SettingGroup id="worktree-setup" note={setting("worktree-setup").detail}>
      {areNone ? <ItemRow label="None yet" className="settings-row-quiet" /> : null}
      {areNone
        ? null
        : lists.map((here) => (
            <SetupsHere key={here.environment.id} here={here} isNamed={areSeveral} />
          ))}
    </SettingGroup>
  )
}

function SetupsHere({
  here,
  isNamed,
}: {
  here: ListHere<RepositorySetups>
  isNamed: boolean
}) {
  const { environment, state } = here
  switch (state.kind) {
    case "reading":
      return <ItemRow label={isNamed ? environment.name : "Loading…"} unavailable />
    case "offline":
      return <ItemRow label={environment.name} detail="Offline." unavailable />
    case "unread":
      return (
        <ItemRow
          label={environment.name}
          detail="Couldn’t read this."
          control={<RowAction onClick={() => void here.readAgain()}>Reload</RowAction>}
        />
      )
    case "ready": {
      const { setups, areMore } = state.list
      const names = setupNames(setups)
      return (
        <>
          {setups.map((setup, at) => (
            <SetupRow
              key={setup.folder}
              setup={setup}
              name={names[at] ?? setup.folder}
              place={isNamed ? environment.name : undefined}
              here={here}
            />
          ))}
          {areMore ? (
            <ItemRow
              label="There are more than fit here"
              className="settings-row-quiet"
            />
          ) : null}
        </>
      )
    }
  }
}

function SetupRow({
  setup,
  name,
  place,
  here,
}: {
  setup: RepositorySetup
  name: string
  place: string | undefined
  here: ListHere<RepositorySetups>
}) {
  const [saving, setSaving] = useState(false)
  const [failed, setFailed] = useState(false)
  const [writingFrom, setWritingFrom] = useState<HTMLElement | null>(null)
  const change = async (patch: Patch): Promise<boolean> => {
    setSaving(true)
    setFailed(false)
    let done = true
    try {
      const { setups: now } = await readSetups(here.gateways)
      const kept = now.find(({ folder }) => folder === setup.folder) ?? setup
      await here.gateways.worktreeSettings.setSetup({ ...kept, ...patch })
    } catch {
      done = false
    }
    await here.readAgain()
    setFailed(!done)
    setSaving(false)
    return done
  }
  const said = failed
    ? "Couldn’t save this change."
    : [place, setup.commands.join(", ")].filter(Boolean).join(" · ")
  return (
    <>
      <ItemRow
        label={name}
        detail={said}
        data-worktree-setup={setup.folder}
        control={
          <span className="settings-worktree-setup-controls" data-paired-actions="">
            <Button
              className="settings-reply-style-view"
              variant="ghost"
              size="sm"
              type="button"
              aria-label={`Edit what runs for ${name}`}
              data-worktree-setup-edit=""
              disabled={saving}
              onClick={(event) => setWritingFrom(event.currentTarget)}
            >
              Edit
            </Button>
            <Toggle
              label={`Get ${name} ready`}
              checked={setup.isOn}
              busy={saving}
              onChange={(isOn) => void change({ isOn })}
            />
          </span>
        }
      />
      {writingFrom ? (
        <CommandsWriter
          name={name}
          saved={setup.commands.join("\n")}
          home={writingFrom.closest<HTMLElement>("[data-surface]")}
          returnFocus={() => writingFrom.focus()}
          onClose={() => setWritingFrom(null)}
          onSave={(commands) => change({ commands })}
        />
      ) : null}
    </>
  )
}

function CommandsWriter({
  name,
  saved,
  home,
  returnFocus,
  onClose,
  onSave,
}: {
  name: string
  saved: string
  home: HTMLElement | null
  returnFocus: () => void
  onClose: () => void
  onSave: (commands: readonly string[]) => Promise<boolean>
}) {
  const [text, setText] = useState(saved)
  const [saving, setSaving] = useState(false)
  const [failed, setFailed] = useState(false)
  const field = useRef<HTMLTextAreaElement>(null)
  const written = writtenCommands(text)
  const cannotSave =
    saving || written.kind !== "commands" || written.commands.join("\n") === saved
  const save = () => {
    if (cannotSave || written.kind !== "commands") return
    setSaving(true)
    setFailed(false)
    void onSave(written.commands).then((done) => {
      setSaving(false)
      if (done) onClose()
      else setFailed(true)
    })
  }
  const trouble =
    written.kind === "too-many"
      ? `This can be up to ${MOST_COMMANDS} commands.`
      : written.kind === "too-long"
        ? "One command is too long."
        : undefined
  return (
    <Dialog
      open
      container={home}
      size="lg"
      className="settings-style-writer"
      data-worktree-setup-writer=""
      title={`Get ${name} ready`}
      description="One command on each line."
      initialFocus={field}
      onReturnFocus={returnFocus}
      onOpenChange={(open) => {
        if (!open && !saving) onClose()
      }}
      footer={
        <>
          <Button variant="tinted" type="button" disabled={saving} onClick={onClose}>
            Cancel
          </Button>
          <Button type="button" disabled={cannotSave} onClick={save}>
            {saving ? "Saving…" : "Save"}
          </Button>
        </>
      }
    >
      <textarea
        ref={field}
        aria-label={`What runs for ${name}`}
        className="settings-input settings-input-wrapped settings-style-writer-field settings-commands-field"
        rows={4}
        value={text}
        readOnly={saving}
        spellCheck={false}
        autoCapitalize="off"
        autoCorrect="off"
        onChange={(event) => setText(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
            event.preventDefault()
            save()
          }
        }}
      />
      {trouble ? (
        <p role="status" className="settings-boat-note">
          {trouble}
        </p>
      ) : failed ? (
        <p role="alert" className="settings-boat-note">
          Couldn’t save that. Try again in a moment.
        </p>
      ) : null}
    </Dialog>
  )
}
