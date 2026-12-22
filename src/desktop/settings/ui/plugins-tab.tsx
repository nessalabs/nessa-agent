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
import type { InstalledApp } from "@nessa/client"
import { Breadcrumb } from "@nessa-ui/react/breadcrumb"
import { Button } from "@nessa-ui/react/button"
import { PageHeader } from "@nessa-ui/react/page-header"
import { SearchField } from "@nessa-ui/react/search-field"
import { InstalledAppsContext } from "../../installed-apps/ui/installed-apps-context"
import {
  AppRunButton,
  AppSettings,
  AppStanding,
} from "../../installed-apps/ui/app-settings"
import {
  useAppChanges,
  type AppChangesHeld,
} from "../../installed-apps/ui/use-app-changes"
import { useAppCatalogue } from "../../installed-apps/ui/use-app-catalogue"
import { appName } from "../../installed-apps/model/app-name"
import { setupIsLive } from "../../installed-apps/model/setup-sheet"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"
import { MarkTile } from "../../ui/mark-tile"
import { Working } from "../../ui/working"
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
  const { add, attempt, dismiss } = catalogue
  const { listing: installed, refresh } = useContext(InstalledAppsContext)
  const changes = useAppChanges()
  const { refused } = changes.state
  const attempted = attemptShown(listing, attempt)
  const settled = attempt !== undefined && attempted === undefined
  useEffect(() => {
    if (settled) dismiss()
  }, [settled, dismiss])
  const go = (event: PluginsViewEvent) => {
    dismiss()
    changes.dismiss()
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
  const attemptOn = (id: string) => (attempted?.card === id ? attempted : undefined)
  const refusedOn = ({ settledBy }: PluginCard) =>
    settledBy?.kind === "app" && settledBy.appId === refused?.appId
      ? refused.words
      : undefined
  if (shown)
    return (
      <PluginPage
        card={shown}
        app={
          installed.kind === "ready"
            ? installed.apps.find(
                ({ appId }) =>
                  shown.settledBy?.kind === "app" && shown.settledBy.appId === appId,
              )
            : undefined
        }
        changes={changes}
        attempt={attemptOn(shown.id)}
        refused={refusedOn(shown)}
        onAdd={onAdd}
        heading={heading}
        onBack={() => go({ kind: "back" })}
        openTab={openTab}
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
        <Button size="sm" onClick={() => openTab("integrations")} data-plugins-add="">
          Add MCP server…
        </Button>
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
              refused={refusedOn(card)}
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
          <Button variant="outline" size="sm" onClick={refresh} data-plugins-again="">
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
                attempt={attemptOn(card.id)}
                onAdd={onAdd}
                onOpen={() => go({ kind: "open", id: card.id })}
              />
            ))}
          </div>
        </section>
      ))}
      {attemptedCard ? null : <Refusal words={attempted?.words} />}
      {cards.some((card) => refusedOn(card) !== undefined) ? null : (
        <Refusal words={refused?.words} />
      )}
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
  refused,
  onAdd,
  onOpen,
}: {
  card: PluginCard
  attempt: AttemptShown | undefined
  refused?: string
  onAdd?: AddPlugin
  onOpen: () => void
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
            {attempt?.adding ? "Adding…" : cardLine(card)}
          </span>
        </span>
        {card.offer === undefined ? <DesktopIcon name="chevronRight" size={15} /> : null}
      </button>
      {card.offer !== undefined && onAdd ? (
        <IconButton
          icon={attempt?.adding ? <Working /> : "add"}
          label={`Add ${card.name}`}
          size="sm"
          aria-busy={attempt?.adding || undefined}
          onClick={(event) => onAdd(card, event.currentTarget)}
          data-plugin-add=""
        />
      ) : null}
      <Refusal words={attempt?.words ?? refused} />
    </div>
  )
}

function PluginPage({
  card,
  app,
  changes,
  attempt,
  refused,
  heading,
  onAdd,
  onBack,
  openTab,
}: {
  card: PluginCard
  app: InstalledApp | undefined
  changes: AppChangesHeld
  attempt: AttemptShown | undefined
  refused: string | undefined
  heading: RefObject<HTMLHeadingElement | null>
  onAdd: AddPlugin | undefined
  onBack: () => void
  openTab: (tab: SettingsTabId) => void
}) {
  const { settledBy } = card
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
          {app ? <AppStanding app={app} /> : null}
        </div>
        {app ? <AppRunButton app={app} changes={changes} /> : null}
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
            aria-busy={attempt?.adding || undefined}
            onClick={(event) => onAdd(card, event.currentTarget)}
            data-plugin-add=""
          >
            {attempt?.adding ? "Adding…" : "Add"}
          </Button>
        ) : null}
      </div>
      <Refusal words={attempt?.words ?? refused} />
      {app ? <AppSettings app={app} name={card.name} changes={changes} /> : null}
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
    </div>
  )
}
