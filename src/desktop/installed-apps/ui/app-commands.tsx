import { useEffect, useId, useRef, useState, type ReactNode } from "react"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import { Switch } from "@nessa-ui/react/switch"
import { isMac } from "../../adapters/platform"
import { chordLabel, chordOf, type Chord } from "../../model/keyboard"
import { RowAction } from "../../settings/ui/settings-controls"
import type { ChatCommand } from "../../workspace/model/chat-command"
import { chooseForCommand } from "../adapters/command-choices"
import {
  assignableChord,
  buttonsShown,
  MAX_COMMAND_BUTTONS,
  shortcutHolder,
} from "../model/command-choices"
import { useChatCommands, useHeldChords } from "./use-chat-commands"
import "./app-commands.css"

const modifiers = ["Meta", "Control", "Alt", "AltGraph", "Shift", "CapsLock", "Fn"]

const askedKeys = isMac
  ? "Hold ⌘ with ⇧ or ⌥ and press a letter or a digit"
  : "Hold Ctrl and Shift and press a letter or a digit"

function useKeyAsked(
  asking: boolean,
  control: { readonly current: HTMLElement | null },
  heard: (event: KeyboardEvent) => void,
  left: () => void,
) {
  const latest = useRef({ heard, left })
  latest.current = { heard, left }
  useEffect(() => {
    if (!asking) return
    const button = control.current?.querySelector("button")
    button?.focus()
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Tab" || modifiers.includes(event.key)) return
      event.preventDefault()
      event.stopImmediatePropagation()
      if (!event.repeat) latest.current.heard(event)
    }
    const onLeave = () => latest.current.left()
    window.addEventListener("keydown", onKeyDown, true)
    button?.addEventListener("blur", onLeave)
    return () => {
      window.removeEventListener("keydown", onKeyDown, true)
      button?.removeEventListener("blur", onLeave)
    }
  }, [asking, control])
}

function ShortcutRow({ appId, command }: { appId: string; command: ChatCommand }) {
  const { groups } = useChatCommands()
  const held = useHeldChords()
  const [asking, setAsking] = useState(false)
  const [refused, setRefused] = useState<string>()
  const control = useRef<HTMLSpanElement>(null)
  const why = useId()
  const ref = { appId, command: command.id }
  const { shortcut } = command
  const settle = (words?: string) => {
    setAsking(false)
    setRefused(words)
  }
  const assign = (chord: Chord) => {
    const holder = shortcutHolder(chord, ref, groups, held, isMac)
    if (holder !== undefined)
      return settle(`${chordLabel(chord, isMac)} is taken by ${holder}`)
    chooseForCommand(ref, { shortcut: chord })
    settle()
  }
  useKeyAsked(
    asking,
    control,
    (event) => {
      if (event.key === "Escape") return settle()
      const chord = assignableChord(event, isMac)
      if (chord) assign(chord)
      else {
        const pressed = chordOf(event, isMac)
        setRefused(
          `${pressed ? chordLabel(pressed, isMac) : event.key} can’t be a shortcut here`,
        )
      }
    },
    () => setAsking(false),
  )
  return (
    <SettingsRow
      label="Shortcut"
      detail={
        <span id={why}>
          {asking
            ? `${askedKeys}. Esc cancels.`
            : shortcut?.heldBy === undefined
              ? "Acts on the chat in front"
              : `Does nothing here: ${shortcut.heldBy} has it`}
        </span>
      }
      data-command-shortcut={command.id}
      control={
        <span ref={control} className="app-command-shortcut">
          {shortcut ? (
            <kbd
              className="settings-kbd"
              data-held={shortcut.heldBy !== undefined || undefined}
            >
              {chordLabel(shortcut.chord, isMac)}
            </kbd>
          ) : null}
          <RowAction
            aria-describedby={why}
            onClick={() => {
              setRefused(undefined)
              if (shortcut) chooseForCommand(ref, { shortcut: undefined })
              else setAsking(true)
            }}
            data-command-shortcut-action={shortcut ? "remove" : "add"}
          >
            {shortcut ? "Remove" : asking ? "Press the keys…" : "Add"}
          </RowAction>
        </span>
      }
    >
      {refused === undefined ? undefined : (
        <p className="app-command-refused" role="alert">
          {refused}
        </p>
      )}
    </SettingsRow>
  )
}

export function AppCommands({
  appId,
  heading,
}: {
  appId: string
  heading: (count: number) => ReactNode
}) {
  const { groups } = useChatCommands()
  const commands = groups.find((group) => group.appId === appId)?.commands ?? []
  if (commands.length === 0) return null
  const full = buttonsShown(groups) >= MAX_COMMAND_BUTTONS
  return (
    <>
      {heading(commands.length)}
      <div className="app-commands">
        {commands.map((command) => {
          const waits = command.buttonWaits === true
          const blocked = full && !command.button && !waits
          return (
            <SettingsGroup key={command.id} title={command.title}>
              <SettingsRow
                label="Button in a chat’s header"
                detail={
                  full && !command.button
                    ? `${MAX_COMMAND_BUTTONS} commands are shown already. Turn one off to show this one.`
                    : undefined
                }
                disabled={blocked}
                data-command-button={command.id}
                control={
                  <Switch
                    checked={command.button || waits}
                    disabled={blocked}
                    onCheckedChange={(button) =>
                      chooseForCommand({ appId, command: command.id }, { button })
                    }
                  />
                }
              />
              <ShortcutRow appId={appId} command={command} />
            </SettingsGroup>
          )
        })}
      </div>
    </>
  )
}
