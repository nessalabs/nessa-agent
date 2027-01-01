import { focusIsLost } from "./use-page-focus"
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
import type { InstalledPlugin } from "@nessa/client/internal"
import { Breadcrumb } from "@nessa-ui/react/breadcrumb"
import { Button } from "@nessa-ui/react/button"
import { PageHeader } from "@nessa-ui/react/page-header"
import { PluginTile } from "@nessa-ui/react/plugin-tile"
import { SearchField } from "@nessa-ui/react/search-field"
import { InstalledAppsContext } from "../../installed-apps/ui/installed-apps-context"
import { AppCommands } from "../../installed-apps/ui/app-commands"
import { AppPermissions } from "../../installed-apps/ui/app-permissions"
import {
  AppRunButton,
  AppSettings,
  AppStanding,
} from "../../installed-apps/ui/app-settings"
import {
  useAppChanges,
  type AppChangesHeld,
} from "../../installed-apps/ui/use-app-changes"
import { useAppFolder } from "../../installed-apps/ui/use-app-folder"
import { useAppCatalogue } from "../../installed-apps/ui/use-app-catalogue"
import { appName } from "../../installed-apps/model/app-name"
import { setupIsLive } from "../../installed-apps/model/setup-sheet"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../ui/menu"
import { MarkTile } from "../../ui/mark-tile"
import { nativeHooksAgents } from "../adapters/native-hooks-gateway"
import {
  addedPlugin,
  changeShown,
  cardLine,
  isWhole,
  listWords,
  offerSections,
  pluginPartWords,
  pluginsListing,
  pluginsViewAfter,
  searchPlugins,
  shownPlugin,
  type ChangeShown,
  type CookieHelperFacts,
  type HooksFacts,
  type InstalledAppFacts,
  type PluginCard,
  type PluginPart,
  type PluginPartKind,
  type PluginSources,
  type PluginsViewEvent,
  type Reading,
} from "../model/plugins"
import {
  settingsCategory,
  settingsTab,
  type SettingsTabId,
} from "../model/settings-catalogue"
import { helperLabels, helperReady, useCookieHelpers } from "./browser-settings"
import { useNativeHooksChoice } from "./native-hooks-rows"
import {
  SettingsHeaderAction,
  SettingsOpenTab,
  SettingsPageChosen,
  settingsHeadingId,
  useOwnHeader,
} from "./settings-controls"
import { appGlyphOf } from "../../ui/app-face/app-glyphs"
import { useActiveWorkspace } from "../../workspace"
import { serverIcons, useMcpServerList } from "./use-mcp-servers"
import "./plugins-tab.css"

const kindIcons: Record<PluginPartKind, DesktopIconRole> = {
  app: "installApp",
  mcpServer: "connections",
  hooks: "access",
  cookieHelper: "site",
  askInNessa: "privacy",
  askOnComputer: "device",
}

const addedElsewhere = "Plugins are added in the Nessa desktop app."

const updatedElsewhere = "Update it in the Nessa desktop app."

const iconOf = (kind: PluginPartKind, of: { readonly place?: PluginPart["place"] }) =>
  of.place ? serverIcons[of.place] : kindIcons[kind]

const ownAppIcon = ({ settledBy, offer }: PluginCard): DesktopIconRole | undefined => {
  const appId = settledBy?.kind === "app" ? settledBy.appId : offer?.appId
  return appId === undefined ? undefined : appGlyphOf(appId)
}

const cardIcon = (card: PluginCard): DesktopIconRole =>
  ownAppIcon(card) ?? iconOf(card.kind, card)

const partIcon = (
  card: PluginCard,
  kind: PluginPartKind,
  part: PluginPart,
): DesktopIconRole =>
  (kind === "app" ? ownAppIcon(card) : undefined) ?? iconOf(kind, part)

const absent = { kind: "absent" } as const

function useAppsReading(): Reading<InstalledAppFacts> {
  const { gateway, listing } = useContext(InstalledAppsContext)
  return useMemo(() => {
    if (!gateway) return absent
    if (listing.kind !== "ready") return { kind: listing.kind }
    return {
      kind: "read",
      items: listing.apps.map((app) => ({
        appId: app.pluginId,
        name: appName(app.pluginId),
        version: app.packageVersion,
        digest: app.digest,
        ...(app.source === undefined ? {} : { source: app.source }),
        ...(app.setup === undefined ? {} : { trust: app.setup.trust }),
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
        on: phase.choice[agent.id] ?? false,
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

function useNamedWorkspace(): string | undefined {
  const active = useActiveWorkspace()
  return active && active.workspaces.length > 1 ? active.activeLabel : undefined
}

function usePluginSources(catalogue: PluginSources["catalogue"]): PluginSources {
  return {
    app: useAppsReading(),
    mcpServer: useMcpServerList(),
    hooks: useHooksReading(),
    cookieHelper: useCookieHelpersReading(),
    catalogue,
  }
}

function ownerTrail(tab: SettingsTabId): string {
  const { category, label } = settingsTab(tab)
  const categoryLabel = settingsCategory(category).label
  return categoryLabel === label ? label : `${categoryLabel} › ${label}`
}

export function PluginsTab() {
  const catalogue = useAppCatalogue()
  const workspace = useNamedWorkspace()
  const sources = usePluginSources(catalogue.reading)
  const listing = pluginsListing(sources, workspace)
  const [query, setQuery] = useState("")
  const [view, dispatch] = useReducer(pluginsViewAfter, {})
  const { add, update } = catalogue
  const { listing: installed, refresh } = useContext(InstalledAppsContext)
  const changes = useAppChanges()
  const { running, refused } = changes.state
  const { dismiss } = changes
  const addFolder = useAppFolder()
  const said = changeShown(listing, changes.state)
  const settled = refused !== undefined && said === undefined
  useEffect(() => {
    if (settled) dismiss()
  }, [settled, dismiss])
  const openTab = useContext(SettingsOpenTab)
  const chosen = useContext(SettingsPageChosen)
  const seenChosen = useRef(chosen)
  const heading = useRef<HTMLHeadingElement>(null)
  const list = useRef<HTMLDivElement>(null)
  const shown = shownPlugin(listing, view.opened)
  const go = (event: PluginsViewEvent) => {
    if (shown === undefined || shown.id === said?.card) dismiss()
    dispatch(event)
  }
  const gone = view.opened !== undefined && shown === undefined
  const added = addedPlugin(listing, view.opened ?? view.adding)?.id
  useEffect(() => {
    if (added !== undefined) dispatch({ kind: "added", id: added })
  }, [added])
  useEffect(() => {
    if (gone) dispatch({ kind: "gone" })
  }, [gone])
  useLayoutEffect(() => {
    if (seenChosen.current === chosen) return
    seenChosen.current = chosen
    dispatch({ kind: "left" })
  }, [chosen])
  useEffect(() => {
    const focus = view.focus
    if (focus?.onlyIfLost && !focusIsLost()) return
    if (focus?.kind === "heading") heading.current?.focus()
    else if (focus?.kind === "card") {
      const card = [
        ...(list.current?.querySelectorAll<HTMLElement>("[data-plugin]") ?? []),
      ].find((each) => each.getAttribute("data-plugin") === focus.id)
      if (card) card.querySelector<HTMLElement>('[data-slot="plugin-tile"]')?.focus()
      else if (list.current && focusIsLost()) focusSearch(list.current)
    }
  }, [view])
  const focusedCard = useRef<string>(undefined)
  useEffect(() => {
    const id = focusedCard.current
    if (id === undefined || added !== undefined || shownPlugin(listing, id)) return
    focusedCard.current = undefined
    if (list.current && focusIsLost()) focusSearch(list.current)
  }, [added, listing])
  useOwnHeader(shown !== undefined)
  const onAdd =
    add &&
    ((card: PluginCard, control: HTMLButtonElement) => {
      const { offer } = card
      if (running !== undefined || offer === undefined) return
      control.focus()
      dispatch({ kind: "add", id: card.id })
      void add({ ...offer, name: card.name })
    })
  const onUpdate =
    update &&
    ((card: PluginCard, control: HTMLButtonElement) => {
      if (running !== undefined || card.update === undefined) return
      control.focus()
      void update({ ...card.update, name: card.name })
    })
  const saidOn = (id: string) => (said?.card === id ? said : undefined)
  if (shown)
    return (
      <PluginPage
        card={shown}
        app={
          installed.kind === "ready"
            ? installed.apps.find(
                ({ pluginId: appId }) =>
                  shown.settledBy?.kind === "app" && shown.settledBy.appId === appId,
              )
            : undefined
        }
        changes={changes}
        said={saidOn(shown.id)}
        onAdd={onAdd}
        onUpdate={onUpdate}
        heading={heading}
        onBack={() => go({ kind: "back" })}
        openTab={openTab}
      />
    )
  const cards = searchPlugins(listing.cards, query)
  const sections = offerSections(searchPlugins(listing.offers, query))
  const fromFolder = refused?.change === "folder" ? refused : undefined
  const addServer = () => openTab("integrations")
  const saidByCard = [...cards, ...sections.flatMap((section) => section.cards)].some(
    (card) => card.id === said?.card,
  )
  return (
    <div
      ref={list}
      className="settings-plugins"
      data-plugins=""
      onFocus={({ target }) => {
        focusedCard.current =
          target.closest("[data-plugin]")?.getAttribute("data-plugin") ?? undefined
      }}
      onBlur={() => {
        focusedCard.current = undefined
      }}
      data-installed-app-changing={running?.change}
    >
      <SettingsHeaderAction>
        {addFolder ? (
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button size="sm" data-plugins-add="">
                Add
                <DesktopIcon name="chevronDown" />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <MenuItem
                disabled={running !== undefined}
                onSelect={addFolder}
                data-plugins-add-folder=""
              >
                App from a folder…
              </MenuItem>
              <MenuItem onSelect={addServer} data-plugins-add-server="">
                <span className="settings-plugins-add-label">
                  {workspace === undefined
                    ? "MCP server…"
                    : `MCP server for ${workspace}…`}
                </span>
              </MenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        ) : (
          <Button size="sm" onClick={addServer} data-plugins-add="">
            <span className="settings-plugins-add-label">
              {workspace === undefined
                ? "Add MCP server…"
                : `Add MCP server for ${workspace}…`}
            </span>
          </Button>
        )}
      </SettingsHeaderAction>
      <div className="settings-plugins-bar">
        <SearchField
          className="settings-plugins-search"
          aria-label="Search plugins"
          placeholder="Search plugins"
          value={query}
          onValueChange={setQuery}
        />
      </div>
      {fromFolder ? <Refusal words={fromFolder.words} /> : null}
      {cards.length > 0 || sections.length === 0 || query.trim() === "" ? (
        <h2 className="settings-plugins-heading">Installed</h2>
      ) : null}
      {cards.length > 0 ? (
        <div className="settings-plugins-grid">
          {cards.map((card) => (
            <PluginCardView
              key={card.id}
              card={card}
              said={saidOn(card.id)}
              onOpen={() => go({ kind: "open", id: card.id })}
            />
          ))}
        </div>
      ) : query.trim() !== "" ? (
        sections.length > 0 ? null : (
          <p className="settings-plugins-note" data-plugins-empty="">
            {`No plugins match “${query.trim()}”.`}
          </p>
        )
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
      {listing.unread.includes("app") ? (
        <div className="settings-plugins-again">
          <Button variant="tinted" size="sm" onClick={refresh} data-plugins-again="">
            Try again
          </Button>
        </div>
      ) : null}
      {sections.map((section) => (
        <section key={section.trust} data-plugins-section={section.trust}>
          <h2 className="settings-plugins-heading">{section.title}</h2>
          <div className="settings-plugins-grid">
            {section.cards.map((card) => (
              <PluginCardView
                key={card.id}
                card={card}
                said={saidOn(card.id)}
                offered={onAdd !== undefined}
                onOpen={() => go({ kind: "open", id: card.id })}
              />
            ))}
          </div>
        </section>
      ))}
      {saidByCard || fromFolder ? null : <Refusal words={said?.words} />}
      {sections.length > 0 && !onAdd ? (
        <p className="settings-plugins-note">{addedElsewhere}</p>
      ) : null}
      {listing.catalogue.kind === "reading" ? (
        <p className="settings-plugins-note" data-plugins-catalogue="reading">
          Reading plugins you could add…
        </p>
      ) : listing.catalogue.kind === "unread" ? (
        <p
          className="settings-plugins-note"
          role="status"
          data-plugins-catalogue="unread"
        >
          {listing.catalogue.text}
        </p>
      ) : null}
    </div>
  )
}

function focusSearch(list: HTMLElement) {
  list.querySelector<HTMLElement>('input[aria-label="Search plugins"]')?.focus()
}

function Refusal({ words }: { words: string | undefined }) {
  if (words === undefined) return null
  return (
    <p className="settings-plugins-note" role="alert" data-plugins-refused="">
      {words}
    </p>
  )
}

function changeLine(said: ChangeShown | undefined): string | undefined {
  if (!said?.adding) return undefined
  return said.updates ? "Updating…" : "Adding…"
}

type AddPlugin = (card: PluginCard, control: HTMLButtonElement) => void

function PluginCardView({
  card,
  said,
  offered = false,
  onOpen,
}: {
  card: PluginCard
  said: ChangeShown | undefined
  offered?: boolean
  onOpen: () => void
}) {
  return (
    <div className="settings-plugin-card" data-plugin={card.id}>
      <PluginTile
        icon={<DesktopIcon name={cardIcon(card)} />}
        name={card.name}
        description={changeLine(said) ?? cardLine(card)}
        problem={card.attention}
        installed={!offered}
        onClick={onOpen}
      />
      <Refusal words={said?.words} />
    </div>
  )
}

function PluginPage({
  card,
  app,
  changes,
  said,
  heading,
  onAdd,
  onUpdate,
  onBack,
  openTab,
}: {
  card: PluginCard
  app: InstalledPlugin | undefined
  changes: AppChangesHeld
  said: ChangeShown | undefined
  heading: RefObject<HTMLHeadingElement | null>
  onAdd: AddPlugin | undefined
  onUpdate: AddPlugin | undefined
  onBack: () => void
  openTab: (tab: SettingsTabId) => void
}) {
  const { settledBy } = card
  const current = card.update === undefined
  useEffect(() => {
    if (current && focusIsLost()) heading.current?.focus()
  }, [current, heading])
  return (
    <div className="settings-plugin-page" data-plugin-page={card.id}>
      <Breadcrumb
        className="settings-plugin-crumb"
        label="Breadcrumb"
        items={[{ label: "Plugins", onSelect: onBack }, { label: card.name }]}
      />
      <div className="settings-plugin-head">
        <MarkTile size="lg">
          <DesktopIcon name={cardIcon(card)} />
        </MarkTile>
        <div className="settings-plugin-words">
          <PageHeader
            level={2}
            title={card.name}
            titleProps={{ id: settingsHeadingId, ref: heading, tabIndex: -1 }}
          />
          <span className="settings-plugin-line">{card.author}</span>
          {app ? <AppStanding app={app} /> : null}
        </div>
        <div className="settings-plugin-actions">
          {settledBy?.kind === "tab" ? (
            <IconButton
              icon="preferences"
              label={`Open ${ownerTrail(settledBy.tab)}`}
              onClick={() => openTab(settledBy.tab)}
              data-plugin-owner=""
            />
          ) : card.offer !== undefined && onAdd ? (
            <Button
              size="sm"
              aria-busy={said?.adding || undefined}
              disabled={changes.state.running !== undefined && !said?.adding}
              onClick={(event) => onAdd(card, event.currentTarget)}
              data-plugin-add=""
            >
              {said?.adding ? "Adding…" : "Add"}
            </Button>
          ) : null}
          {card.update && onUpdate ? (
            <Button
              size="sm"
              variant="tinted"
              aria-busy={said?.adding || undefined}
              disabled={changes.state.running !== undefined && !said?.adding}
              onClick={(event) => onUpdate(card, event.currentTarget)}
              data-plugin-update=""
            >
              {said?.adding ? "Updating…" : "Update"}
            </Button>
          ) : null}
          {app ? <AppRunButton app={app} changes={changes} /> : null}
        </div>
      </div>
      <Refusal words={said?.words} />
      {card.update ? (
        <p className="settings-plugin-about">
          {`Version ${card.update.version} is ready. ${
            onUpdate
              ? "Updating stops any chats it has running. Its data stays."
              : updatedElsewhere
          }`}
        </p>
      ) : null}
      {app ? (
        <AppSettings app={app} name={card.name} changes={changes}>
          <AppInNessa app={app} name={card.name} />
        </AppSettings>
      ) : null}
      {card.offer?.description === undefined ? null : (
        <p className="settings-plugin-about">{card.offer.description}</p>
      )}
      {card.offer !== undefined && !onAdd ? (
        <p className="settings-plugins-note">{addedElsewhere}</p>
      ) : null}
      {card.parts.map((group) => (
        <section key={group.kind} className="settings-plugin-parts">
          <h3 className="settings-plugin-parts-heading">
            {pluginPartWords[group.kind]}
            <span>{group.items.length}</span>
          </h3>
          {group.items.map((part, index) => (
            <div key={index} className="settings-plugin-part">
              <MarkTile>
                <DesktopIcon name={partIcon(card, group.kind, part)} />
              </MarkTile>
              <span className="settings-plugin-words">
                <span className="settings-plugin-name">{part.name}</span>
                {part.detail === undefined ? null : (
                  <span className="settings-plugin-line">{part.detail}</span>
                )}
              </span>
            </div>
          ))}
        </section>
      ))}
    </div>
  )
}

function AppInNessa({ app, name }: { app: InstalledPlugin; name: string }) {
  const { pluginId: appId, digest } = app
  return (
    <>
      <section className="settings-plugin-parts" data-plugin-commands="">
        <AppCommands
          key={appId}
          appId={appId}
          heading={(count) => (
            <h3 className="settings-plugin-parts-heading">
              Commands on a chat
              <span>{count}</span>
            </h3>
          )}
        />
      </section>
      <section className="settings-plugin-parts">
        <AppPermissions
          key={appId}
          appId={appId}
          digest={digest}
          name={name}
          heading={(count) => (
            <h3 className="settings-plugin-parts-heading">
              {pluginPartWords.askInNessa}
              {count === undefined ? null : <span>{count}</span>}
            </h3>
          )}
        />
      </section>
    </>
  )
}
