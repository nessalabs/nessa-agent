import {
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
  type RefObject,
} from "react"
import { Breadcrumb } from "@nessa-ui/react/breadcrumb"
import { Button } from "@nessa-ui/react/button"
import { PageHeader } from "@nessa-ui/react/page-header"
import { SearchField } from "@nessa-ui/react/search-field"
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
import {
  cardLine,
  isWhole,
  listWords,
  pluginKindWords,
  pluginsListing,
  pluginsViewAfter,
  searchPlugins,
  shownPlugin,
  type CookieHelperFacts,
  type HooksFacts,
  type InstalledAppFacts,
  type PluginCard,
  type PluginKind,
  type PluginPart,
  type PluginSources,
  type Reading,
} from "../model/plugins"
import {
  settingsCategory,
  settingsTab,
  type SettingsTabId,
} from "../model/settings-catalogue"
import { helperLabels, helperReady, useCookieHelpers } from "./browser-settings"
import { hooksChoiceWords, useNativeHooksChoice } from "./native-hooks-rows"
import {
  SettingsOpenTab,
  SettingsPageChosen,
  settingsHeadingId,
  useOwnHeader,
} from "./settings-controls"
import { serverIcons, useMcpServerList } from "./use-mcp-servers"
import "./plugins-tab.css"

const kindIcons: Record<PluginKind, DesktopIconRole> = {
  app: "installApp",
  mcpServer: "connections",
  hooks: "access",
  cookieHelper: "site",
}

const iconOf = (kind: PluginKind, of: { readonly place?: PluginPart["place"] }) =>
  of.place ? serverIcons[of.place] : kindIcons[kind]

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
      })),
    }
  }, [gateway, listing])
}

function useHooksReading(): Reading<HooksFacts> {
  const { phase } = useNativeHooksChoice()
  if (phase.kind !== "ready") return { kind: phase.kind }
  const unconfigured = phase.unconfigured ?? []
  return {
    kind: "read",
    items: nativeHooksAgents()
      .filter((agent) => !unconfigured.includes(agent.id))
      .map((agent) => ({
        agent: agent.id,
        name: agent.name,
        state: phase.choice[agent.id] ? hooksChoiceWords.on : hooksChoiceWords.off,
      })),
  }
}

function useCookieHelpersReading(): Reading<CookieHelperFacts> {
  const helpers = useCookieHelpers()
  if (helpers.kind !== "read") return { kind: helpers.kind }
  return {
    kind: "read",
    items: helpers.helpers.map((helper, index) => ({
      index,
      hosts: helper.hosts,
      state: helperLabels[helper.state],
      ready: helperReady(helper.state),
    })),
  }
}

function usePluginSources(): PluginSources {
  return {
    app: useAppsReading(),
    mcpServer: useMcpServerList(),
    hooks: useHooksReading(),
    cookieHelper: useCookieHelpersReading(),
  }
}

function ownerTrail(tab: SettingsTabId): string {
  const { category, label } = settingsTab(tab)
  const categoryLabel = settingsCategory(category).label
  return categoryLabel === label ? label : `${categoryLabel} › ${label}`
}

export function PluginsTab() {
  const sources = usePluginSources()
  const listing = pluginsListing(sources)
  const [query, setQuery] = useState("")
  const [view, dispatch] = useReducer(pluginsViewAfter, {})
  const openTab = useContext(SettingsOpenTab)
  const chosen = useContext(SettingsPageChosen)
  const seenChosen = useRef(chosen)
  const heading = useRef<HTMLHeadingElement>(null)
  const list = useRef<HTMLDivElement>(null)
  const shown = shownPlugin(listing, view.opened)
  const gone = view.opened !== undefined && shown === undefined
  useEffect(() => {
    if (gone) dispatch({ kind: "left" })
  }, [gone])
  useLayoutEffect(() => {
    if (seenChosen.current === chosen) return
    seenChosen.current = chosen
    dispatch({ kind: "left" })
  }, [chosen])
  useEffect(() => {
    const focus = view.focus
    if (focus?.kind === "heading") heading.current?.focus()
    else if (focus?.kind === "card")
      [...(list.current?.querySelectorAll<HTMLElement>("[data-plugin]") ?? [])]
        .find((card) => card.getAttribute("data-plugin") === focus.id)
        ?.querySelector<HTMLButtonElement>(".settings-plugin-open")
        ?.focus()
  }, [view])
  useOwnHeader(shown !== undefined)
  if (shown)
    return (
      <PluginPage
        card={shown}
        heading={heading}
        onBack={() => dispatch({ kind: "back" })}
        onOwner={() => openTab(shown.owner)}
      />
    )
  const cards = searchPlugins(listing.cards, query)
  return (
    <div ref={list} className="settings-plugins" data-plugins="">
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
              <DesktopIcon name={kindIcons.mcpServer} />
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
              onOpen={() => dispatch({ kind: "open", id: card.id })}
              onOwner={() => openTab(card.owner)}
            />
          ))}
        </div>
      ) : query.trim() !== "" ? (
        <p className="settings-plugins-note" data-plugins-empty="">
          {`No plugins match “${query.trim()}”.`}
        </p>
      ) : isWhole(listing) ? (
        <p className="settings-plugins-note" data-plugins-empty="">
          Nothing installed yet.
        </p>
      ) : null}
      {listing.reading.length > 0 ? (
        <p className="settings-plugins-note" data-plugins-reading="">
          {`Reading ${listWords(listing.reading)}…`}
        </p>
      ) : null}
      {listing.notes.map((note) => (
        <p
          key={note}
          className="settings-plugins-note"
          role="status"
          data-plugins-unread=""
        >
          {note}
        </p>
      ))}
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
          <DesktopIcon name={iconOf(card.kind, card)} />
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
  heading,
  onBack,
  onOwner,
}: {
  card: PluginCard
  heading: RefObject<HTMLHeadingElement | null>
  onBack: () => void
  onOwner: () => void
}) {
  return (
    <div className="settings-plugin-page" data-plugin-page={card.id}>
      <Breadcrumb
        className="settings-plugin-crumb"
        label="Breadcrumb"
        items={[{ label: "Plugins", onSelect: onBack }, { label: card.name }]}
      />
      <div className="settings-plugin-head">
        <MarkTile size="lg">
          <DesktopIcon name={iconOf(card.kind, card)} />
        </MarkTile>
        <div className="settings-plugin-words">
          <PageHeader
            level={2}
            title={card.name}
            titleProps={{ id: settingsHeadingId, ref: heading, tabIndex: -1 }}
          />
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
              <MarkTile>
                <DesktopIcon name={iconOf(group.kind, part)} />
              </MarkTile>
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
