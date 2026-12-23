import { AgentRuntimesTab } from "./agent-runtimes-tab"
import { Agent37Row } from "./agent37-row"
import { InstalledAppsTab } from "../../installed-apps/ui/installed-apps-tab"
import { BoatRow } from "./boat-row"
import { NessaCloudRow } from "./nessa-cloud-row"
import { PeopleTab } from "./people-tab"
import { TeamsTab } from "./teams-tab"
import { EnterpriseTab } from "../enterprise/ui/enterprise-tab"
import { UsageTab } from "./usage-tab"
import { DefaultCloudRow } from "../../clouds/ui/default-cloud-row"
import { VaultPassphraseControl, useVaultSource, useVaultTouchId } from "../../../vault"
import {
  useCallback,
  useContext,
  useState,
  type ComponentType,
  type ReactNode,
} from "react"
import { replayOnboarding } from "../../../host"
import { useIconFamilyPreference } from "../../adapters/icon-family-preference"
import { useTintFromPicture } from "../../adapters/header-image"
import { useColorSchemePreference } from "../../adapters/color-scheme-preference"
import { useThemePreference } from "../../adapters/theme-preference"
import { useSwitchSurface } from "../../ui/surface-switch"
import { iconFamilies } from "../../model/icon-family"
import { chordLabel } from "../../model/keyboard"
import { isMac } from "../../adapters/platform"
import {
  setting,
  settingsTab,
  type SettingsCategoryId,
  type SettingsTabId,
} from "../model/settings-catalogue"
import { version as appVersion } from "../../../../package.json"
import { colorSchemeChoices, type ColorSchemeChoice } from "../../model/color-scheme"
import { desktopThemes } from "../../model/theme"
import { workspaceLayouts } from "../../model/workspace-layout"
import { useWorkspaceLayoutPreference } from "../../adapters/workspace-layout-preference"
import { labelOf } from "../../adapters/key-bindings"
import { commandName } from "../../installed-apps/model/command-choices"
import { useChatCommands } from "../../installed-apps/ui/use-chat-commands"
import { useMotionPreference } from "../../adapters/motion-preference"
import {
  useZoomAvailable,
  zoomNames,
  zoomShortcuts,
  type ZoomCommand,
} from "../../adapters/window-zoom"
import {
  useBesidePreference,
  useDriftPreference,
  useGreetingPreference,
  useNewTabRecentsPreference,
  usePictureInConversationsPreference,
  useRunningFirstPreference,
  useSubagentsPreview,
} from "../../adapters/window-preferences"
import { motionChoices } from "../../model/motion"
import {
  selectSessionListChosen,
  shortcutNames,
  toggleSessionList,
  useActiveWorkspace,
  workspaceShortcuts,
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace"
import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"
import {
  Choice,
  FoundSetting,
  Group,
  ItemRow,
  Row,
  SettingsKeys,
  RowAction,
  Segmented,
  SettingsGateOpen,
  Toggle,
} from "./settings-controls"
import { RentedMachinesRows } from "./rented-machines-rows"
import { GithubRow } from "./github-row"
import { VoiceKeyRow } from "./voice-key-row"
import { IntegrationsTab } from "./integrations-tab"
import { PluginsTab } from "./plugins-tab"
import { LinkedDevicesTab } from "./linked-devices-tab"
import { GatewaysTab } from "./gateways-tab"
import { WebhooksTab } from "./webhooks-tab"
import { DecisionSettingsRows } from "./decision-settings-rows"
import { ReplyStyleControl } from "./reply-style-control"
import {
  DecisionSettingsContext,
  GithubContext,
  useReplyStyleGateway,
} from "./settings-wiring"
import { ConnectNote } from "./connect-note"
import { TerminalResumeRows } from "./terminal-resume-rows"
import { BrowserTab } from "./browser-settings"
import { NativeHooksRows } from "./native-hooks-rows"
import { LaunchSourceRows } from "./launch-source-rows"
import { PermissionRuleRows, TrustedAppRows } from "./permission-rule-rows"
import { ReviewNoticeRows } from "./review-notice-rows"
import { PermissionGrantRows } from "../../permissions/ui/permission-grant-rows"
import {
  appFeatures,
  changeFeatures,
  featureOn,
  useFeatureSettings,
  type AppFeature,
} from "../../app-mode"

export const settingsCategoryPages: Record<SettingsCategoryId, ComponentType> = {
  appearance: AppearancePage,
  workspace: WorkspacePage,
  chat: ChatPage,
  plugins: PluginsTab,
  terminal: TerminalResumeRows,
  browser: BrowserTab,
  accounts: AccountsPage,
  security: SecurityPage,
  devices: LinkedDevicesTab,
  privacy: PrivacyPage,
  advanced: AdvancedPage,
  about: AboutTab,
  agents: AgentRuntimesTab,
  integrations: IntegrationsTab,
  gateways: GatewaysTab,
  webhooks: WebhooksTab,
  people: PeopleTab,
  teams: TeamsTab,
  enterprise: EnterpriseTab,
  usage: UsageTab,
}

function Section({ id, children }: { id: SettingsTabId; children: ReactNode }) {
  const gateOpen = useContext(SettingsGateOpen)
  const gate = settingsTab(id).gate
  if (gate !== undefined && !gateOpen(gate)) return null
  return (
    <div className="settings-section" data-section={id}>
      {children}
    </div>
  )
}

/* ——— Appearance ——— */

function AppearancePage() {
  return (
    <>
      <Section id="theme">
        <ThemeTab />
      </Section>
      <Section id="header">
        <HeaderTab />
      </Section>
      <Section id="motion">
        <MotionTab />
      </Section>
      <Section id="new-tab">
        <NewTabTab />
      </Section>
    </>
  )
}

const colorSchemeIcons: Record<ColorSchemeChoice, DesktopIconRole> = {
  system: "device",
  light: "daylight",
  dark: "nightScene",
}

function ThemeTab() {
  const [colorScheme, setColorScheme] = useColorSchemePreference()
  const [theme, setTheme] = useThemePreference()
  const [family, setFamily] = useIconFamilyPreference()
  // Every colour changes at once: one crossfade of the window, not each
  // surface's own transition on its own clock.
  const switchSurface = useSwitchSurface()
  return (
    <Group>
      <Row id="color-scheme">
        <Segmented
          value={colorScheme}
          onChange={(next) => void switchSurface(() => setColorScheme(next))}
          options={colorSchemeChoices}
          art={(id) => <DesktopIcon name={colorSchemeIcons[id]} />}
        />
      </Row>
      <Row id="theme-colour">
        <Segmented
          value={theme}
          onChange={(next) => void switchSurface(() => setTheme(next))}
          options={desktopThemes}
          art={(id) => <span className="settings-theme-dot" data-desktop-theme={id} />}
        />
      </Row>
      <Row id="icon-family">
        <Segmented value={family} onChange={setFamily} options={iconFamilies} />
      </Row>
    </Group>
  )
}

function HeaderTab() {
  const [tint, setTint] = useTintFromPicture()
  const [greeting, setGreeting] = useGreetingPreference()
  const [inConversations, setInConversations] = usePictureInConversationsPreference()
  return (
    <Group title="Header picture" note="Change the picture from Customize on Home.">
      <Row id="tint-from-picture">
        <Toggle checked={tint} onChange={setTint} />
      </Row>
      <Row id="picture-in-conversations">
        <Toggle
          checked={inConversations === "on"}
          onChange={(on) => setInConversations(on ? "on" : "off")}
        />
      </Row>
      <Row id="show-greeting">
        <Toggle
          checked={greeting === "on"}
          onChange={(on) => setGreeting(on ? "on" : "off")}
        />
      </Row>
    </Group>
  )
}

function NewTabTab() {
  const [recents, setRecents] = useNewTabRecentsPreference()
  return (
    <Group>
      <Row id="new-tab-recents">
        <Toggle
          checked={recents === "on"}
          onChange={(on) => setRecents(on ? "on" : "off")}
        />
      </Row>
    </Group>
  )
}

function MotionTab() {
  const [motion, setMotion] = useMotionPreference()
  const [drift, setDrift] = useDriftPreference()
  return (
    <Group title="Motion" note="System follows your OS Reduce motion setting.">
      <Row id="animations">
        <Segmented value={motion} onChange={setMotion} options={motionChoices} />
      </Row>
      <Row id="drifting-light">
        <Toggle checked={drift === "on"} onChange={(on) => setDrift(on ? "on" : "off")} />
      </Row>
    </Group>
  )
}

/* ——— Workspace ——— */

function WorkspacePage() {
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
      <Section id="installed-apps">
        <InstalledAppsTab />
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

function RepliesSection() {
  const replyStyle = useReplyStyleGateway()
  return (
    <Group title="Replies">
      <div data-setting="reply-style" data-disabled={!replyStyle || undefined}>
        <ReplyStyleControl gateway={replyStyle} />
      </div>
    </Group>
  )
}

function ChatPage() {
  const decisions = useContext(DecisionSettingsContext)
  const replies = useReplyStyleGateway()
  return (
    <>
      {decisions || replies ? null : <ConnectNote />}
      <Section id="decisions">
        <DecisionSettingsRows />
      </Section>
      <Section id="replies">
        <RepliesSection />
      </Section>
    </>
  )
}

function AccountsPage() {
  const isLocal = useActiveWorkspace()?.isLocal ?? true
  const [clouds, setClouds] = useState(0)
  const changed = useCallback(() => setClouds((n) => n + 1), [])
  const { gateway } = useContext(GithubContext)
  return (
    <>
      {gateway ? null : <ConnectNote />}
      <Group>
        <NessaCloudRow />
        <GithubRow />
        {isLocal ? <VoiceKeyRow /> : null}
      </Group>
      <Group title="Cloud workspaces">
        <BoatRow onChange={changed} />
        <Agent37Row onChange={changed} />
        <DefaultCloudRow seen={clouds} />
      </Group>
      <RentedMachinesRows />
    </>
  )
}

function SecurityPage() {
  const vault = useVaultSource()
  if (!vault)
    return (
      <p className="settings-footnote">
        Open Nessa’s desktop app to change how it locks.
      </p>
    )
  return (
    <Group>
      <Row id="vault-passphrase">
        <VaultPassphraseControl />
      </Row>
      <TouchIdRow />
    </Group>
  )
}

function TouchIdRow() {
  const touchId = useVaultTouchId()
  const found = useContext(FoundSetting) === "vault-touch-id"
  const entry = setting("vault-touch-id")
  if (!touchId?.available) return null
  return (
    <ItemRow
      setting="vault-touch-id"
      found={found}
      label={entry.label}
      detail={touchId.saved ? undefined : entry.detail}
      control={
        <Toggle
          checked={touchId.saved}
          disabled={!touchId.saved || touchId.busy}
          onChange={(on) => {
            if (!on) void touchId.forget()
          }}
        />
      }
    />
  )
}

function PrivacyPage() {
  return (
    <>
      <Section id="access">
        <PermissionRuleRows />
        <TrustedAppRows />
        <ReviewNoticeRows />
        <PermissionGrantRows />
      </Section>
      <Section id="native-hooks">
        <NativeHooksRows />
      </Section>
    </>
  )
}

/* ——— Advanced ——— */

function AdvancedPage() {
  return (
    <>
      <Section id="mode">
        <ModeTab />
      </Section>
      <Section id="experimental">
        <ExperimentalTab />
      </Section>
      <Section id="mock-agents">
        <LaunchSourceRows />
      </Section>
      <Section id="setup">
        <SetupTab />
      </Section>
    </>
  )
}

/**
 * The app's mode. Simple shows a fixed set of features and offers no
 * choice; Advanced lists every feature with its own switch
 * (`app-mode/model/app-mode.ts` owns the list and what each mode shows).
 */
function ModeTab() {
  const settings = useFeatureSettings()
  const advanced = settings.mode === "advanced"
  return (
    <>
      <Group>
        <Row id="advanced-mode">
          <Toggle
            checked={advanced}
            onChange={(on) =>
              changeFeatures({ kind: "mode", mode: on ? "advanced" : "simple" })
            }
          />
        </Row>
      </Group>
      {advanced ? (
        <Group title="Features">
          {appFeatures.map((feature: AppFeature) => (
            <ItemRow
              key={feature.id}
              label={feature.label}
              detail={feature.detail}
              data-feature={feature.id}
              control={
                <Toggle
                  checked={featureOn(settings, feature.id)}
                  onChange={(on) =>
                    changeFeatures({ kind: "feature", id: feature.id, on })
                  }
                />
              }
            />
          ))}
        </Group>
      ) : null}
    </>
  )
}

/** Previews of features not settled yet, each a switch. */
function ExperimentalTab() {
  const [preview, setPreview] = useSubagentsPreview()
  return (
    <Group>
      <Row id="subagents-preview">
        <Toggle
          checked={preview === "on"}
          onChange={(on) => setPreview(on ? "on" : "off")}
        />
      </Row>
    </Group>
  )
}

export function SetupTab() {
  const [state, setState] = useState<"idle" | "opening" | "failed">("idle")
  const replay = () => {
    setState("opening")
    replayOnboarding().then(
      () => setState("idle"),
      () => setState("failed"),
    )
  }
  return (
    <Group
      note={state === "failed" ? "Setup did not open. Try again in a moment." : undefined}
    >
      <Row id="replay-onboarding">
        <RowAction disabled={state === "opening"} onClick={replay}>
          Replay
        </RowAction>
      </Row>
    </Group>
  )
}

/* ——— About ——— */

function AboutTab() {
  return (
    <>
      <p className="settings-about">
        <strong>nessa</strong> <span>Studio</span>
      </p>
      <Group>
        <Row id="version">
          <span className="settings-value">{appVersion}</span>
        </Row>
      </Group>
    </>
  )
}
