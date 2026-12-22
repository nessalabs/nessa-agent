import { useContext, useLayoutEffect, useRef, useState, type ReactNode } from "react"
import {
  Activity,
  CalendarDays,
  FlaskConical,
  GitPullRequest,
  GraduationCap,
  HardDrive,
  SquareKanban,
  WandSparkles,
  type LucideIcon,
} from "lucide-react"
import { Breadcrumb } from "@nessa-ui/react/breadcrumb"
import { Button } from "@nessa-ui/react/button"
import { SearchField } from "@nessa-ui/react/search-field"
import { OutsideApps } from "../installed-apps/ui/outside-apps"
import { InstalledAppsContext } from "../installed-apps/ui/installed-apps-context"
import {
  Group,
  ItemRow,
  RowAction,
  SettingsPageChosen,
  Toggle,
  settingsHeadingId,
  useOwnHeader,
} from "../settings/ui/settings-controls"
import { DesktopIcon } from "../ui/icons"
import { MarkTile } from "../ui/mark-tile"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../ui/menu"
import { openMountedApp } from "./driver"
import { mockState, setMock, useMock } from "./model"
import { Pick } from "./publish-dialog"
import "./publish.css"

interface Ask {
  readonly id: string
  readonly label: string
  readonly detail?: string
  readonly off?: true
}

type PartKind = "App" | "MCP server" | "Skill" | "Hook" | "Issue provider"

interface Plugin {
  readonly id: string
  readonly Icon: LucideIcon
  readonly name: string
  readonly by: string
  readonly version: string
  readonly line: string
  readonly team?: true
  readonly parts: readonly (readonly [PartKind, string])[]
  readonly asks: readonly Ask[]
}

const chats: Ask = { id: "chats", label: "Start chats in its own project" }
const files: Ask = { id: "files", label: "Save files to your Library" }
const notify: Ask = { id: "notify", label: "Show notifications", off: true }

const catalogue: readonly Plugin[] = [
  {
    id: "student",
    Icon: GraduationCap,
    name: "Student workspace",
    by: "Nessa",
    version: "1.3.0",
    line: "Classes, deadlines and study",
    parts: [
      ["App", "Student workspace"],
      ["Skill", "Study sheet"],
      ["Skill", "Quiz me"],
    ],
    asks: [chats, files, notify],
  },
  {
    id: "github",
    Icon: GitPullRequest,
    name: "GitHub",
    by: "Nessa",
    version: "2.1.0",
    line: "Issues, pull requests and CI",
    parts: [
      ["MCP server", "GitHub"],
      ["Issue provider", "GitHub issues"],
      ["Skill", "Review a pull request"],
    ],
    asks: [
      {
        id: "signin",
        label: "Use your GitHub sign-in",
        detail: "Comments and opens pull requests as you.",
      },
    ],
  },
  {
    id: "drive",
    Icon: HardDrive,
    name: "Google Drive",
    by: "Nessa",
    version: "1.0.2",
    line: "Docs, Sheets and Slides",
    parts: [["MCP server", "Google Drive"]],
    asks: [{ id: "signin", label: "Read and change your Drive files" }],
  },
  {
    id: "calendar",
    Icon: CalendarDays,
    name: "Calendar",
    by: "Nessa",
    version: "1.1.0",
    line: "Events and free time",
    parts: [["MCP server", "Calendar"]],
    asks: [{ id: "signin", label: "Read and change your calendar" }],
  },
  {
    id: "lab",
    Icon: FlaskConical,
    name: "Lab notes",
    by: "Your team",
    version: "0.4.2",
    line: "Experiments and readings",
    team: true,
    parts: [["App", "Lab notes"]],
    asks: [chats, files, notify],
  },
  {
    id: "ops",
    Icon: Activity,
    name: "Ops console",
    by: "Your team",
    version: "3.2.0",
    line: "Services, alerts and deploys",
    team: true,
    parts: [
      ["App", "Ops console"],
      ["MCP server", "Metrics"],
      ["Hook", "Note after each deploy"],
    ],
    asks: [
      {
        id: "run",
        label: "Run programs on this computer",
        detail: "Has the same access to your files as you do.",
      },
      chats,
      notify,
    ],
  },
  {
    id: "jira",
    Icon: SquareKanban,
    name: "Jira",
    by: "Your team",
    version: "0.9.0",
    line: "Jira issues on your boards",
    team: true,
    parts: [["Issue provider", "Jira"]],
    asks: [{ id: "signin", label: "Use your Jira sign-in" }],
  },
  {
    id: "format",
    Icon: WandSparkles,
    name: "Format on save",
    by: "Your team",
    version: "1.0.0",
    line: "Tidies code after each edit",
    team: true,
    parts: [["Hook", "After each edit"]],
    asks: [{ id: "run", label: "Run programs on this computer" }],
  },
]

const studentApp = "student-workspace"

const open = (id: string | null) => setMock({ plugin: id })

function Tile({ plugin, size }: { plugin: Plugin; size?: "lg" }) {
  return (
    <MarkTile size={size ?? "md"}>
      <plugin.Icon strokeWidth={1.7} />
    </MarkTile>
  )
}

export function MockPlugins() {
  const id = useMock((state) => state.plugin)
  const chosen = useContext(SettingsPageChosen)
  const seen = useRef(chosen)
  useLayoutEffect(() => {
    if (seen.current === chosen) return
    seen.current = chosen
    if (mockState().scene.startsWith("plugins-")) return
    open(null)
  }, [chosen])
  useOwnHeader(id !== null)
  const plugin = catalogue.find((each) => each.id === id)
  return plugin ? <PluginPage key={plugin.id} plugin={plugin} /> : <List />
}

function List() {
  const installed = useMock((state) => state.plugins)
  const [query, setQuery] = useState("")
  const wanted = query.trim().toLocaleLowerCase()
  const found = catalogue.filter((each) =>
    `${each.name} ${each.line}`.toLocaleLowerCase().includes(wanted),
  )
  const has = (each: Plugin) => installed.includes(each.id)
  const sections: readonly [string, readonly Plugin[]][] = [
    ["Installed", found.filter(has)],
    ["Made by Nessa", found.filter((each) => !has(each) && !each.team)],
    ["From your team", found.filter((each) => !has(each) && each.team)],
  ]
  return (
    <div className="settings-plugins pm-plugins">
      <div className="settings-plugins-bar">
        <SearchField
          className="settings-plugins-search"
          aria-label="Search plugins"
          placeholder="Search plugins"
          value={query}
          onValueChange={setQuery}
        />
        <DropdownMenu modal={false}>
          <DropdownMenuTrigger asChild>
            <Button size="sm">
              Add
              <DesktopIcon name="chevronDown" />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <MenuItem>From a folder…</MenuItem>
            <MenuItem>MCP server…</MenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
      {found.length === 0 ? (
        <p className="settings-plugins-note">Nothing matches.</p>
      ) : null}
      {sections.map(([title, plugins]) =>
        plugins.length === 0 ? null : (
          <section key={title}>
            <h2 className="settings-plugins-heading">{title}</h2>
            <div className="settings-plugins-grid">
              {plugins.map((each) => (
                <button
                  key={each.id}
                  type="button"
                  className="pm-plugin"
                  aria-label={has(each) ? each.name : `Add ${each.name}`}
                  onClick={() => open(each.id)}
                >
                  <Tile plugin={each} />
                  <span className="settings-plugin-words">
                    <span className="settings-plugin-name">{each.name}</span>
                    <span className="settings-plugin-line">{each.line}</span>
                  </span>
                  <DesktopIcon name={has(each) ? "chevronRight" : "add"} size={15} />
                </button>
              ))}
            </div>
          </section>
        ),
      )}
    </div>
  )
}

function Page({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div className="settings-plugin-page pm-plugin-page">
      <Breadcrumb
        className="settings-plugin-crumb"
        label="Breadcrumb"
        items={[{ label: "Plugins", onSelect: () => open(null) }, { label: name }]}
      />
      {children}
    </div>
  )
}

type Updates = "ask" | "auto"
const updates: Readonly<Record<Updates, string>> = {
  ask: "Ask me first",
  auto: "Install by themselves",
}

function PluginPage({ plugin }: { plugin: Plugin }) {
  const installed = useMock((state) => state.plugins.includes(plugin.id))
  const chosen = useMock((state) => state.pluginAsks)
  const { listing, setMounted } = useContext(InstalledAppsContext)
  const [ownPin, setOwnPin] = useState(false)
  const [when, setWhen] = useState<Updates>("ask")
  const [leaving, setLeaving] = useState(false)
  const app =
    plugin.id === "student" && listing.kind === "ready"
      ? listing.apps.find((each) => each.appId === studentApp)
      : undefined
  const pinned = app ? !!app.mountedSidebar : ownPin
  const pin = (on: boolean) => {
    if (app) void setMounted(app.appId, on)
    else setOwnPin(on)
  }
  const isApp = plugin.parts.some(([kind]) => kind === "App")
  const remove = () => {
    if (app) void setMounted(app.appId, false)
    setMock({
      plugin: null,
      plugins: mockState().plugins.filter((each) => each !== plugin.id),
    })
  }
  return (
    <Page name={plugin.name}>
      <div className="settings-plugin-head">
        <Tile plugin={plugin} size="lg" />
        <div className="settings-plugin-words">
          <h1 id={settingsHeadingId} className="pm-plugin-name">
            {plugin.name}
          </h1>
          <span className="settings-plugin-line">
            {plugin.by} · {plugin.version}
          </span>
        </div>
        {!installed ? (
          <Button
            variant="inverse"
            size="30"
            onClick={() => setMock({ plugins: [...mockState().plugins, plugin.id] })}
          >
            Add
          </Button>
        ) : app ? (
          <Button
            variant="tinted"
            size="30"
            onClick={() => {
              if (!pinned) pin(true)
              openMountedApp(app.appId)
            }}
          >
            Open
          </Button>
        ) : null}
      </div>
      {installed ? (
        <Group>
          {isApp ? (
            <ItemRow
              label="Show in the sidebar"
              control={
                <Toggle label="Show in the sidebar" checked={pinned} onChange={pin} />
              }
            />
          ) : null}
          <ItemRow
            label="New versions"
            control={
              <span className="pm-plugin-pick">
                <Pick
                  value={when}
                  names={updates}
                  label="New versions"
                  onPick={setWhen}
                />
              </span>
            }
          />
        </Group>
      ) : null}
      <Group title={installed ? "It can" : "It asks to"}>
        {plugin.asks.map((ask) => {
          const key = `${plugin.id}:${ask.id}`
          const on = Object.hasOwn(chosen, key) ? chosen[key] === true : !ask.off
          return (
            <ItemRow
              key={ask.id}
              label={ask.label}
              detail={ask.detail}
              control={
                <Toggle
                  label={ask.label}
                  checked={on}
                  onChange={(next) =>
                    setMock({
                      pluginAsks: { ...mockState().pluginAsks, [key]: next },
                    })
                  }
                />
              }
            />
          )
        })}
      </Group>
      <Group title="Comes with">
        {plugin.parts.map(([kind, name]) => (
          <ItemRow
            key={kind + name}
            label={name}
            control={<span className="pm-number">{kind}</span>}
          />
        ))}
      </Group>
      {installed ? (
        <Group>
          <ItemRow
            label={leaving ? `Remove ${plugin.name}?` : "Remove"}
            detail={
              leaving
                ? isApp
                  ? "Its project and chats go too. Saved artifacts stay in your Library."
                  : "Chats that use it lose it right away."
                : undefined
            }
            control={
              leaving ? (
                <span className="pm-plugin-leave">
                  <RowAction onClick={() => setLeaving(false)}>Keep it</RowAction>
                  <Button variant="danger" size="28" onClick={remove}>
                    Remove
                  </Button>
                </span>
              ) : (
                <RowAction onClick={() => setLeaving(true)}>Remove…</RowAction>
              )
            }
          />
        </Group>
      ) : null}
    </Page>
  )
}

export function OutsideKeys() {
  const { outsideKeys, requestId } = useContext(InstalledAppsContext)
  return <OutsideApps gateway={outsideKeys} requestId={requestId} />
}
