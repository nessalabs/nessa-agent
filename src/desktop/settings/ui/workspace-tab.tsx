import { useState } from "react"
import { chordLabel } from "../../model/keyboard"
import { isMac } from "../../adapters/platform"
import { workspaceLayouts } from "../../model/workspace-layout"
import { useWorkspaceLayoutPreference } from "../../adapters/workspace-layout-preference"
import { labelOf } from "../../adapters/key-bindings"
import { commandName } from "../../installed-apps/model/command-choices"
import { useChatCommands } from "../../installed-apps/ui/use-chat-commands"
import { pageKeys, tabKeyNames } from "../../issues/ui/tab-keys"
import {
  useZoomAvailable,
  zoomNames,
  zoomShortcuts,
  type ZoomCommand,
} from "../../adapters/window-zoom"
import {
  useBesidePreference,
  useRunningFirstPreference,
} from "../../adapters/window-preferences"
import {
  selectSessionListChosen,
  shortcutNames,
  toggleSessionList,
  workspaceShortcuts,
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace"
import { setting } from "../model/settings-catalogue"
import { DesktopIcon } from "../../ui/icons"
import { AskKeysRow } from "./ask-keys-row"
import { Choice, Group, ItemRow, Row, SettingsKeys, Toggle } from "./settings-controls"
import { Section } from "./settings-section"

export function WorkspaceTab() {
  const [layout, setLayout] = useWorkspaceLayoutPreference()
  const dispatch = useWorkspaceDispatch()
  const list = useWorkspaceSelector(selectSessionListChosen)
  const [runningFirst, setRunningFirst] = useRunningFirstPreference()
  const [beside, setBeside] = useBesidePreference()
  return (
    <>
      <Section id="layout">
        <Group>
          <Row id="workspace-layout">
            <Choice
              label={setting("workspace-layout").label}
              value={layout}
              onChange={setLayout}
              options={workspaceLayouts}
            />
          </Row>
        </Group>
      </Section>
      <Section id="sessions">
        <Group title="Chats">
          <Row id="show-session-list">
            <Toggle
              checked={list}
              onChange={(open) => dispatch(toggleSessionList({ open }))}
            />
          </Row>
          <Row id="running-first">
            <Toggle
              checked={runningFirst === "on"}
              onChange={(on) => setRunningFirst(on ? "on" : "off")}
            />
          </Row>
          <Row id="cmd-click-beside">
            <Toggle
              checked={beside === "on"}
              onChange={(on) => setBeside(on ? "on" : "off")}
            />
          </Row>
        </Group>
      </Section>
      <Section id="keyboard">
        <ShortcutsPreview />
      </Section>
    </>
  )
}

function ShortcutsPreview() {
  const zooms = useZoomAvailable()
  const [expanded, setExpanded] = useState(false)
  const { groups } = useChatCommands()
  const all = [
    {
      key: "settings",
      label: "Settings",
      chord: chordLabel({ code: "Comma", command: true }, isMac),
    },
    ...(zooms
      ? (Object.keys(zoomNames) as ZoomCommand[]).map((command) => ({
          key: `zoom-${command}`,
          label: zoomNames[command],
          chord: labelOf(zoomShortcuts, command),
        }))
      : []),
    ...workspaceShortcuts.map((binding) => ({
      key: binding.command,
      label: shortcutNames[binding.command],
      chord: chordLabel(binding.chord, isMac),
    })),
    ...pageKeys.map(({ command, chord }) => ({
      key: `tab-${command}`,
      label: tabKeyNames[command],
      chord: chordLabel(chord, isMac),
    })),
    ...groups.flatMap(({ appId, appName, commands }) =>
      commands.flatMap(({ id, title, shortcut }) =>
        shortcut === undefined || shortcut.heldBy !== undefined
          ? []
          : [
              {
                key: `plugin-${appId}-${id}`,
                label: commandName({ title }, { appName }),
                chord: chordLabel(shortcut.chord, isMac),
              },
            ],
      ),
    ),
  ]
  const shown = expanded ? all : all.slice(0, 3)
  return (
    <Group title="Shortcuts">
      <AskKeysRow />
      {shown.map((item) => (
        <ItemRow
          key={item.key}
          setting={item.key === "settings" ? "shortcuts" : undefined}
          label={item.label}
          control={<SettingsKeys>{item.chord}</SettingsKeys>}
        />
      ))}
      {all.length > 3 ? (
        <button
          type="button"
          className="settings-row-link"
          onClick={() => setExpanded((was) => !was)}
        >
          <span>
            {expanded ? "Show fewer shortcuts" : `View all ${all.length} shortcuts`}
          </span>
          <DesktopIcon
            name={expanded ? "chevronUp" : "chevronRight"}
            className="settings-row-link-chevron"
          />
        </button>
      ) : null}
    </Group>
  )
}
