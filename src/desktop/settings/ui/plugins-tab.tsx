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
import { AppCommands } from "../../installed-apps/ui/app-commands"
import { AppPermissions } from "../../installed-apps/ui/app-permissions"
import { useAppCatalogue } from "../../installed-apps/ui/use-app-catalogue"
import { appName } from "../../installed-apps/model/app-name"
import { setupIsLive } from "../../installed-apps/model/setup-sheet"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"
import { MarkTile } from "../../ui/mark-tile"
import { Working } from "../../ui/working"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../ui/menu"
import { nativeHooksAgents } from "../adapters/native-hooks-gateway"
import {
  addedPlugin,
  attemptShown,
  cardLine,
  isWhole,
  listWords,
  offerSections,
  pluginPartWords,
  pluginsListing,
  pluginsViewAfter,
  searchPlugins,
  shownPlugin,
  type AttemptShown,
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
import { hooksChoiceWords, useNativeHooksChoice } from "./native-hooks-rows"
import {
  SettingsOpenTab,
  SettingsPageChosen,
  settingsHeadingId,
  useOwnHeader,
} from "./settings-controls"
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
  const sources = usePluginSources(catalogue.reading)
  const listing = pluginsListing(sources)
  const [query, setQuery] = useState("")
  const [view, dispatch] = useReducer(pluginsViewAfter, {})
  const { add, update, attempt, dismiss } = catalogue
  const attempted = attemptShown(listing, attempt)
  const settled = attempt !== undefined && attempted === undefined
  useEffect(() => {
    if (settled) dismiss()
  }, [settled, dismiss])
  const go = (event: PluginsViewEvent) => {
    dismiss()
    dispatch(event)
  }
  const openTab = useContext(SettingsOpenTab)
  const chosen = useContext(SettingsPageChosen)
  const seenChosen = useRef(chosen)
  const heading = useRef<HTMLHeadingElement>(null)
  const list = useRef<HTMLDivElement>(null)
  const shown = shownPlugin(listing, view.opened)
  const gone = view.opened !== undefined && shown === undefined
  const added = addedPlugin(listing, view.opened ?? view.adding)?.id
  useEffect(() => {
    if (added !== undefined) dispatch({ kind: "added", id: added })
  }, [added])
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
    if (focus?.onlyIfLost && !focusIsLost()) return
    if (focus?.kind === "heading") heading.current?.focus()
    else if (focus?.kind === "card") {
      const card = [
        ...(list.current?.querySelectorAll<HTMLElement>("[data-plugin]") ?? []),
      ].find((each) => each.getAttribute("data-plugin") === focus.id)
      if (card) card.querySelector<HTMLElement>(".settings-plugin-open")?.focus()
      else if (focusIsLost())
        list.current
          ?.querySelector<HTMLElement>('input[aria-label="Search plugins"]')
          ?.focus()
    }
  }, [view])
  useOwnHeader(shown !== undefined)
  const onAdd =
    add &&
    ((card: PluginCard, control: HTMLButtonElement) => {
      const { offer } = card
      if (attempted?.adding || offer === undefined) return
      control.focus()
      dispatch({ kind: "add", id: card.id })
      void add({ ...offer, name: card.name })
    })
  const onUpdate =
    update &&
    ((card: PluginCard, control: HTMLButtonElement) => {
      if (attempted?.adding || card.update === undefined) return
      control.focus()
      void update({ ...card.update, name: card.name })
    })
  const attemptOn = (id: string) => (attempted?.card === id ? attempted : undefined)
  if (shown)
    return (
      <PluginPage
        card={shown}
        attempt={attemptOn(shown.id)}
        onAdd={onAdd}
        onUpdate={onUpdate}
        heading={heading}
        onBack={() => go({ kind: "back" })}
        onOwner={() => openTab(shown.owner)}
      />
    )
  const cards = searchPlugins(listing.cards, query)
  const sections = offerSections(searchPlugins(listing.offers, query))
  const attemptedCard = [...cards, ...sections.flatMap((section) => section.cards)].some(
    (card) => card.id === attempted?.card,
  )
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
      {cards.length > 0 || sections.length === 0 || query.trim() === "" ? (
        <h2 className="settings-plugins-heading">Installed</h2>
      ) : null}
      {cards.length > 0 ? (
        <div className="settings-plugins-grid">
          {cards.map((card) => (
            <PluginCardView
              key={card.id}
              card={card}
              attempt={attemptOn(card.id)}
              onOpen={() => go({ kind: "open", id: card.id })}
              onOwner={() => openTab(card.owner)}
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
      {sections.map((section) => (
        <section key={section.trust} data-plugins-section={section.trust}>
          <h2 className="settings-plugins-heading">{section.title}</h2>
          <div className="settings-plugins-grid">
            {section.cards.map((card) => (
              <PluginCardView
                key={card.id}
                card={card}
                attempt={attemptOn(card.id)}
                onAdd={onAdd}
                onOpen={() => go({ kind: "open", id: card.id })}
                onOwner={() => openTab(card.owner)}
              />
            ))}
          </div>
        </section>
      ))}
      {attemptedCard ? null : <Refusal words={attempted?.words} />}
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

function focusIsLost(): boolean {
  const active = document.activeElement
  return active === null || active === document.body
}

function Refusal({ words }: { words: string | undefined }) {
  if (words === undefined) return null
  return (
    <p className="settings-plugins-note" role="alert" data-plugins-refused="">
      {words}
    </p>
  )
}

type AddPlugin = (card: PluginCard, control: HTMLButtonElement) => void

function PluginCardView({
  card,
  attempt,
  onAdd,
  onOpen,
  onOwner,
}: {
  card: PluginCard
  attempt: AttemptShown | undefined
  onAdd?: AddPlugin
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
            {attempt?.adding
              ? attempt.updates
                ? "Updating…"
                : "Adding…"
              : cardLine(card)}
          </span>
        </span>
      </button>
      {card.offer === undefined ? (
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
      ) : onAdd ? (
        <IconButton
          icon={attempt?.adding ? <Working /> : "add"}
          label={`Add ${card.name}`}
          size="sm"
          aria-busy={attempt?.adding || undefined}
          onClick={(event) => onAdd(card, event.currentTarget)}
          data-plugin-add=""
        />
      ) : null}
      <Refusal words={attempt?.words} />
    </div>
  )
}

function PluginPage({
  card,
  attempt,
  heading,
  onAdd,
  onUpdate,
  onBack,
  onOwner,
}: {
  card: PluginCard
  attempt: AttemptShown | undefined
  heading: RefObject<HTMLHeadingElement | null>
  onAdd: AddPlugin | undefined
  onUpdate: AddPlugin | undefined
  onBack: () => void
  onOwner: () => void
}) {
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
        {card.offer === undefined ? (
          <IconButton
            icon="preferences"
            label={`Open ${ownerTrail(card.owner)}`}
            onClick={onOwner}
            data-plugin-owner=""
          />
        ) : onAdd ? (
          <Button
            size="sm"
            aria-busy={attempt?.adding || undefined}
            onClick={(event) => onAdd(card, event.currentTarget)}
            data-plugin-add=""
          >
            {attempt?.adding ? "Adding…" : "Add"}
          </Button>
        ) : null}
        {card.update && onUpdate ? (
          <Button
            size="sm"
            aria-busy={attempt?.adding || undefined}
            onClick={(event) => onUpdate(card, event.currentTarget)}
            data-plugin-update=""
          >
            {attempt?.adding ? "Updating…" : "Update"}
          </Button>
        ) : null}
      </div>
      <Refusal words={attempt?.words} />
      {card.update ? (
        <p className="settings-plugin-about">
          {`Version ${card.update.version} is ready. ${
            onUpdate
              ? "Updating stops any chats it has running. Its data stays."
              : updatedElsewhere
          }`}
        </p>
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
                <DesktopIcon name={iconOf(group.kind, part)} />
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
      {card.app === undefined ? null : (
        <section className="settings-plugin-parts" data-plugin-commands="">
          <AppCommands
            key={card.app.appId}
            appId={card.app.appId}
            heading={(count) => (
              <h3 className="settings-plugin-parts-heading">
                Commands on a chat
                <span>{count}</span>
              </h3>
            )}
          />
        </section>
      )}
      {card.app === undefined ? null : (
        <section className="settings-plugin-parts">
          <AppPermissions
            key={card.app.appId}
            appId={card.app.appId}
            digest={card.app.digest}
            name={card.name}
            heading={(count) => (
              <h3 className="settings-plugin-parts-heading">
                {pluginPartWords.askInNessa}
                {count === undefined ? null : <span>{count}</span>}
              </h3>
            )}
          />
        </section>
      )}
    </div>
  )
}
