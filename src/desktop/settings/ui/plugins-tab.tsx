import { useContext, useEffect, useMemo, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { SearchField } from "@nessa-ui/react/search-field"
import { browserProfile, hasNativeHost } from "../../../host/window"
import { InstalledAppsContext } from "../../installed-apps/ui/installed-apps-context"
import { appName } from "../../installed-apps/model/app-name"
import { setupIsLive } from "../../installed-apps/model/setup-sheet"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"
import { MarkTile } from "../../ui/mark-tile"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../ui/menu"
import { nativeHooksAgents } from "../adapters/native-hooks-gateway"
import { authorizationLabel, commandLine, sentences } from "../model/mcp-servers"
import {
  cardLine,
  pluginKindWords,
  pluginsListing,
  searchPlugins,
  shownPlugin,
  type CookieHelperFacts,
  type HooksFacts,
  type InstalledAppFacts,
  type McpServerFacts,
  type PluginCard,
  type PluginKind,
  type PluginSources,
  type Reading,
} from "../model/plugins"
import {
  settingsCategory,
  settingsTab,
  type SettingsTabId,
} from "../model/settings-catalogue"
import { helperLabels } from "./browser-settings"
import { SettingsOpenTab } from "./settings-controls"
import { McpServersContext, NativeHooksContext } from "./settings-wiring"
import "./plugins-tab.css"

const kindIcons: Record<PluginKind, DesktopIconRole> = {
  app: "installApp",
  mcpServer: "server",
  hooks: "access",
  cookieHelper: "site",
}

const absent = { kind: "absent" } as const

function useAppsReading(): Reading<InstalledAppFacts> {
  const { gateway, listing } = useContext(InstalledAppsContext)
  return useMemo(() => {
    if (!gateway) return absent
    if (listing.kind !== "ready") return { kind: listing.kind }
    return {
      kind: "read",
      items: listing.apps.map((app) => ({
        appId: app.appId,
        name: appName(app.appId),
        version: app.packageVersion,
        ...(app.source === undefined ? {} : { source: app.source }),
        live: setupIsLive(app.setup),
        running: (app.running ?? 0) > 0,
      })),
    }
  }, [gateway, listing])
}

function hostOf(url: string): string {
  try {
    return new URL(url).host || url
  } catch {
    return url
  }
}

function useServersReading(): Reading<McpServerFacts> {
  const { gateway } = useContext(McpServersContext)
  const [reading, setReading] = useState<Reading<McpServerFacts>>(absent)
  useEffect(() => {
    if (!gateway) {
      setReading(absent)
      return
    }
    let current = true
    setReading({ kind: "reading" })
    void gateway.list().then((outcome) => {
      if (!current) return
      if (!outcome.ok) {
        setReading({ kind: "unread" })
        return
      }
      setReading({
        kind: "read",
        items: outcome.value.servers.map((server) => {
          const attention = authorizationLabel(server)
          return {
            name: server.name,
            managed: server.managed,
            enabled: server.enabled,
            where: server.managed
              ? sentences.managed
              : server.url
                ? hostOf(server.url)
                : commandLine(server.command, server.args, true),
            ...(attention === undefined ? {} : { attention }),
          }
        }),
      })
    })
    return () => {
      current = false
    }
  }, [gateway])
  return reading
}

function useHooksReading(): Reading<HooksFacts> {
  const gateway = useContext(NativeHooksContext)
  const [reading, setReading] = useState<Reading<HooksFacts>>(absent)
  useEffect(() => {
    if (!gateway) {
      setReading(absent)
      return
    }
    let current = true
    setReading({ kind: "reading" })
    void gateway.read().then((outcome) => {
      if (!current) return
      if (!outcome.ok) {
        setReading({ kind: "unread" })
        return
      }
      const unconfigured = outcome.unconfigured ?? []
      setReading({
        kind: "read",
        items: nativeHooksAgents()
          .filter((agent) => !unconfigured.includes(agent.id))
          .map((agent) => ({
            agent: agent.id,
            name: agent.name,
            allowed: outcome.choice[agent.id],
          })),
      })
    })
    return () => {
      current = false
    }
  }, [gateway])
  return reading
}

function useCookieHelpersReading(): Reading<CookieHelperFacts> {
  const native = hasNativeHost()
  const [reading, setReading] = useState<Reading<CookieHelperFacts>>(
    native ? { kind: "reading" } : absent,
  )
  useEffect(() => {
    if (!native) return
    let current = true
    void browserProfile({ kind: "helpers" }).then((answer) => {
      if (!current) return
      setReading(
        answer.kind === "helpers"
          ? {
              kind: "read",
              items: answer.helpers.map((helper) => ({
                hosts: helper.hosts,
                state: helperLabels[helper.state],
                ready: helper.state === "ready",
              })),
            }
          : { kind: "unread" },
      )
    })
    return () => {
      current = false
    }
  }, [native])
  return reading
}

function usePluginSources(): PluginSources {
  return {
    app: useAppsReading(),
    mcpServer: useServersReading(),
    hooks: useHooksReading(),
    cookieHelper: useCookieHelpersReading(),
  }
}

function ownerTrail(tab: SettingsTabId): string {
  const { category, label } = settingsTab(tab)
  const categoryLabel = settingsCategory(category).label
  return categoryLabel === label ? label : `${categoryLabel} › ${label}`
}

function listWords(kinds: readonly PluginKind[]): string {
  const named = kinds.map((kind) => pluginKindWords[kind].many)
  if (named.length < 2) return named.join("")
  return `${named.slice(0, -1).join(", ")} and ${named[named.length - 1]}`
}

export function PluginsTab() {
  const sources = usePluginSources()
  const listing = pluginsListing(sources)
  const [query, setQuery] = useState("")
  const [opened, setOpened] = useState<string>()
  const openTab = useContext(SettingsOpenTab)
  const shown = shownPlugin(listing, opened)
  if (shown)
    return (
      <PluginPage
        card={shown}
        onBack={() => setOpened(undefined)}
        onOwner={() => openTab(shown.owner)}
      />
    )
  const cards = searchPlugins(listing.cards, query)
  return (
    <div className="settings-plugins" data-plugins="">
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
            <Button size="sm" data-plugins-add="">
              Add
              <DesktopIcon name="chevronDown" />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <MenuItem onSelect={() => openTab("installed-apps")}>
              <DesktopIcon name="installApp" />
              App…
            </MenuItem>
            <MenuItem onSelect={() => openTab("integrations")}>
              <DesktopIcon name="server" />
              MCP server…
            </MenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
      <h2 className="settings-plugins-heading">Installed</h2>
      {cards.length > 0 ? (
        <div className="settings-plugins-grid">
          {cards.map((card) => (
            <PluginCardView
              key={card.id}
              card={card}
              onOpen={() => setOpened(card.id)}
              onOwner={() => openTab(card.owner)}
            />
          ))}
        </div>
      ) : (
        <p className="settings-plugins-note" data-plugins-empty="">
          {query.trim() === ""
            ? "Nothing installed yet."
            : `No plugins match “${query.trim()}”.`}
        </p>
      )}
      {listing.reading.length > 0 ? (
        <p className="settings-plugins-note" data-plugins-reading="">
          {`Reading ${listWords(listing.reading)}…`}
        </p>
      ) : null}
      {listing.unread.length > 0 ? (
        <p className="settings-plugins-note" role="status" data-plugins-unread="">
          {`Couldn’t read ${listWords(listing.unread)}.`}
        </p>
      ) : null}
    </div>
  )
}

function PluginCardView({
  card,
  onOpen,
  onOwner,
}: {
  card: PluginCard
  onOpen: () => void
  onOwner: () => void
}) {
  return (
    <div className="settings-plugin-card" data-plugin={card.id}>
      <button type="button" className="settings-plugin-open" onClick={onOpen}>
        <MarkTile>
          <DesktopIcon name={kindIcons[card.kind]} />
        </MarkTile>
        <span className="settings-plugin-words">
          <span className="settings-plugin-name">{card.name}</span>
          <span
            className="settings-plugin-line"
            data-problem={card.attention || undefined}
          >
            {cardLine(card)}
          </span>
        </span>
      </button>
      <DropdownMenu modal={false}>
        <DropdownMenuTrigger asChild>
          <IconButton
            icon="moreHorizontal"
            label={`More for ${card.name}`}
            size="sm"
            data-plugin-more=""
          />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <MenuItem onSelect={onOpen} data-plugin-details="">
            <DesktopIcon name="details" />
            Details
          </MenuItem>
          <MenuItem onSelect={onOwner} data-plugin-owner="">
            <DesktopIcon name="preferences" />
            {`Open ${ownerTrail(card.owner)}`}
          </MenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  )
}

function PluginPage({
  card,
  onBack,
  onOwner,
}: {
  card: PluginCard
  onBack: () => void
  onOwner: () => void
}) {
  return (
    <div className="settings-plugin-page" data-plugin-page={card.id}>
      <nav className="settings-plugin-crumb" aria-label="Breadcrumb">
        <button type="button" onClick={onBack} data-plugin-back="">
          Plugins
        </button>
        <DesktopIcon name="chevronRight" />
        <span aria-current="page">{card.name}</span>
      </nav>
      <div className="settings-plugin-head">
        <MarkTile size="lg">
          <DesktopIcon name={kindIcons[card.kind]} />
        </MarkTile>
        <div className="settings-plugin-words">
          <h2 className="settings-plugin-title">{card.name}</h2>
          <span className="settings-plugin-line">{card.author}</span>
        </div>
        <IconButton
          icon="preferences"
          label={`Open ${ownerTrail(card.owner)}`}
          onClick={onOwner}
          data-plugin-owner=""
        />
      </div>
      {card.parts.map((group) => (
        <section key={group.kind} className="settings-plugin-parts">
          <h3 className="settings-plugin-parts-heading">
            {pluginKindWords[group.kind].many}
            <span>{group.items.length}</span>
          </h3>
          {group.items.map((part, index) => (
            <div key={index} className="settings-plugin-part">
              <DesktopIcon name={kindIcons[group.kind]} />
              <span className="settings-plugin-words">
                <span className="settings-plugin-name">{part.name}</span>
                <span className="settings-plugin-line">{part.detail}</span>
              </span>
            </div>
          ))}
        </section>
      ))}
    </div>
  )
}
