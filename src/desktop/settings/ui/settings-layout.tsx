/**
 * Settings' markup. It takes what `useSettingsSurface` decided and does not
 * read the workspace store or dispatch.
 */
import {
  Fragment,
  useCallback,
  useContext,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
  type RefObject,
} from "react"
import { PortalContainerProvider } from "@nessa-ui/react/lib/portal-container"
import { composing } from "../../ui/composing"
import { DesktopAmbient } from "../../ui/ambient-light"
import { IdentityButton, IdentityRow } from "../../ui/identity"
import { EdgePeekStrip } from "../../ui/edge-peek-strip"
import { InstalledAppsContext } from "../../installed-apps/ui/installed-apps-context"
import { settingsSidebar } from "../model/settings-sidebar"
import {
  settingsCategory,
  settingsCategoryKind,
  settingsNavSection,
  settingsResultKey,
  type SettingsCategoryId,
  type SettingsCategoryKind,
  type SettingsMatch,
  type SettingsScopeId,
  type SettingsTab,
  type SettingsTabId,
} from "../model/settings-catalogue"
import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"
import {
  FoundSetting,
  SettingsGateOpen,
  SettingsGroupSurface,
  SettingsHeaderPlace,
  SettingsOpenTab,
  SettingsOwnHeader,
  SettingsPageChosen,
  settingsHeadingId,
} from "./settings-controls"
import { EnvironmentScope, EnvironmentTarget } from "./environment-context"
import { EnvironmentPicker } from "./environment-picker"
import { SettingsMasthead } from "./settings-masthead"
import { settingsCategoryPages } from "./settings-tabs"
import type { SettingsSurfaceModel } from "./use-settings-surface"
import "./settings.css"
import { tooltip } from "../../ui/tooltip"

/** Each category's icon in the sidebar, for every category the catalogue has. */
const categoryIcons: Record<SettingsCategoryId, DesktopIconRole> = {
  appearance: "appearance",
  workspace: "workspace",
  chat: "chatSettings",
  plugins: "installApp",
  terminal: "terminal",
  browser: "site",
  accounts: "connections",
  security: "privateChannel",
  devices: "phone",
  privacy: "privacy",
  advanced: "advanced",
  about: "about",
  agents: "model",
  integrations: "server",
  gateways: "cloudDevice",
  webhooks: "share",
  people: "teams",
  teams: "teams",
  organization: "workspace",
  enterprise: "teams",
  usage: "timer",
}

export function SettingsLayout(model: SettingsSurfaceModel) {
  const {
    hostKind,
    browserSurface,
    theme,
    onClose,
    rootRef,
    toggleRef,
    sidebarRef,
    scrollRef,
    searchRef,
    resultsRef,
    contentRef,
    sidebarOpen,
    revealed,
    peek,
    toggleSidebar,
    revealSidebar,
    sidebarAction,
    sidebarShortcut,
    scope,
    scopes,
    chooseScope,
    category,
    pageKey,
    environment,
    pickEnvironment,
    environmentScope,
    categories,
    chooseCategory,
    chosen,
    gateOpen,
    tab,
    tabs,
    tabsShown,
    query,
    setQuery,
    results,
    found,
    picked,
    showTab,
    go,
    openTab,
    ownHeader,
    setOwnHeader,
    moveInResults,
  } = model
  const Page = settingsCategoryPages[category]
  const kind = settingsCategoryKind(category)
  const pageTitle = settingsCategory(category).label
  const sidebarLabel = `${sidebarAction} (${sidebarShortcut})`
  const scopeListRef = useRef<HTMLDivElement>(null)
  // Where the UI kit's layers opened from a page land — a modal, a menu, a
  // tooltip. Settings is a fixed layer above the window, so one portalled to
  // the body would be drawn underneath it; inside, it paints over the page.
  const [layers, setLayers] = useState<HTMLDivElement | null>(null)
  const { showSheetIn } = useContext(InstalledAppsContext)
  const placeLayers = useCallback(
    (node: HTMLDivElement | null) => {
      setLayers(node)
      showSheetIn(node)
    },
    [showSheetIn],
  )
  const onScopeKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    const index = scopes.findIndex((each) => each.id === scope)
    const next =
      event.key === "ArrowRight"
        ? (index + 1) % scopes.length
        : event.key === "ArrowLeft"
          ? (index - 1 + scopes.length) % scopes.length
          : event.key === "Home"
            ? 0
            : event.key === "End"
              ? scopes.length - 1
              : -1
    const target = scopes[next]
    if (!target) return
    event.preventDefault()
    chooseScope(target.id)
    scopeListRef.current
      ?.querySelector<HTMLElement>(`[data-scope="${target.id}"]`)
      ?.focus()
  }
  let displayedIndex = 0
  const groupedResults: readonly {
    scope: SettingsScopeId
    label: string
    items: { match: SettingsMatch; index: number }[]
  }[] = scopes
    .map((each) => ({
      scope: each.id,
      label: each.label,
      items: results
        .filter((match) => match.scope === each.id)
        .map((match) => ({ match, index: displayedIndex++ })),
    }))
    .filter((group) => group.items.length > 0)
  return (
    <PortalContainerProvider container={layers}>
      <div
        ref={rootRef}
        className="settings"
        data-cover="settings"
        data-host={hostKind}
        data-surface={browserSurface ? "browser" : "window"}
        data-desktop-theme={theme}
        data-sidebar={sidebarOpen ? "open" : "closed"}
        data-peek={revealed || undefined}
        style={{ "--settings-sidebar-w": `${settingsSidebar.width}px` } as CSSProperties}
        role="dialog"
        aria-modal="true"
        aria-label="Settings"
        tabIndex={-1}
      >
        <DesktopAmbient />

        <div className="settings-titlebar">
          <button
            ref={toggleRef}
            type="button"
            className="settings-titlebar-button"
            aria-label={sidebarLabel}
            {...tooltip(sidebarAction, { shortcut: sidebarShortcut })}
            aria-expanded={sidebarOpen}
            aria-controls="settings-sidebar"
            onClick={toggleSidebar}
          >
            <DesktopIcon name="sidebar" />
          </button>
        </div>

        {sidebarOpen ? null : <EdgePeekStrip peek={peek} onDragOut={revealSidebar} />}
        <div
          ref={sidebarRef}
          id="settings-sidebar"
          className="settings-sidebar"
          inert={!sidebarOpen && !revealed}
          aria-hidden={(!sidebarOpen && !revealed) || undefined}
          {...(sidebarOpen ? {} : peek.holders)}
        >
          <nav className="settings-glass" aria-label="Settings categories">
            <div className="settings-sidebar-top">
              <div
                ref={scopeListRef}
                className="settings-scopes"
                role="tablist"
                aria-label="Settings scope"
                onKeyDown={onScopeKeyDown}
              >
                {scopes.map((item) => (
                  <button
                    key={item.id}
                    type="button"
                    role="tab"
                    className="settings-scope"
                    data-scope={item.id}
                    {...(item.id === "teams" ? tooltip(item.label) : {})}
                    aria-selected={item.id === scope}
                    tabIndex={item.id === scope ? 0 : -1}
                    onClick={() => chooseScope(item.id)}
                  >
                    <span className="settings-scope-label">{item.label}</span>
                  </button>
                ))}
              </div>

              <label className="settings-search">
                <DesktopIcon name="search" />
                <input
                  ref={searchRef}
                  type="search"
                  placeholder="Search settings"
                  aria-label="Search settings"
                  aria-controls="settings-results"
                  value={query}
                  onChange={(event) => setQuery(event.target.value)}
                  onKeyDown={(event) => {
                    if (composing(event)) return
                    const firstDisplayed = groupedResults[0]?.items[0]?.match
                    if (event.key === "Enter" && firstDisplayed) {
                      go(firstDisplayed)
                    } else if (event.key === "ArrowDown") {
                      event.preventDefault()
                      resultsRef.current?.querySelector("button")?.focus()
                    } else if (event.key === "Escape" && query) {
                      event.stopPropagation()
                      setQuery("")
                    }
                  }}
                />
                {query ? (
                  <button
                    type="button"
                    className="settings-search-clear"
                    aria-label="Clear search"
                    onClick={() => {
                      setQuery("")
                      searchRef.current?.focus()
                    }}
                  >
                    <DesktopIcon name="close" />
                  </button>
                ) : null}
              </label>
            </div>

            {query.trim() ? (
              <ul
                ref={resultsRef}
                id="settings-results"
                className="settings-nav"
                aria-label="Search results"
              >
                {groupedResults.map((group) => (
                  <Fragment key={group.scope}>
                    <li className="settings-nav-group" role="presentation">
                      {group.label}
                    </li>
                    {group.items.map(({ match, index }) => (
                      <li key={settingsResultKey(match)}>
                        <button
                          type="button"
                          className="settings-nav-item settings-result"
                          aria-current={
                            settingsResultKey(match) === picked ? "true" : undefined
                          }
                          onClick={() => go(match)}
                          onKeyDown={(event) => moveInResults(event, index)}
                        >
                          <DesktopIcon
                            name={categoryIcons[match.category]}
                            className="settings-nav-icon"
                          />
                          <span className="settings-result-text">
                            <span>{match.label}</span>
                            {match.trail ? <small>{match.trail}</small> : null}
                          </span>
                        </button>
                      </li>
                    ))}
                  </Fragment>
                ))}
                {results.length === 0 ? (
                  <li className="settings-nav-empty">No results for “{query.trim()}”</li>
                ) : null}
              </ul>
            ) : (
              <ul className="settings-nav">
                {categories.map((item, index) => {
                  const section = settingsNavSection(item.id)
                  const before = index > 0 ? categories[index - 1] : undefined
                  const opens =
                    before !== undefined && settingsNavSection(before.id) !== section
                  return (
                    <Fragment key={item.id}>
                      {opens ? (
                        <li className="settings-nav-gap" role="separator" />
                      ) : null}
                      <li>
                        <button
                          type="button"
                          className="settings-nav-item"
                          aria-current={item.id === category ? "page" : undefined}
                          onClick={() => chooseCategory(item.id)}
                        >
                          <DesktopIcon
                            name={categoryIcons[item.id]}
                            className="settings-nav-icon"
                          />
                          {item.label}
                        </button>
                      </li>
                    </Fragment>
                  )
                })}
              </ul>
            )}

            {/* Where "nessa Studio" opened Settings, the way back to the app. */}
            <IdentityRow as="div" mark="none">
              <IdentityButton
                product="Studio"
                back
                label="Back to nessa Studio"
                onClick={onClose}
              />
            </IdentityRow>
          </nav>
        </div>

        <main
          ref={contentRef}
          className="settings-content"
          aria-labelledby={settingsHeadingId}
        >
          <div className="settings-bar">
            <span className="settings-bar-title" aria-hidden="true">
              {ownHeader ? null : pageTitle}
            </span>
            {sidebarOpen ? null : (
              <button
                type="button"
                className="settings-titlebar-button settings-bar-close"
                aria-label="Close Settings"
                {...tooltip("Close Settings")}
                onClick={onClose}
              >
                <DesktopIcon name="close" />
              </button>
            )}
          </div>
          <div ref={scrollRef} className="settings-scroll">
            <SettingsGroupSurface.Provider value="card">
              <SettingsPage
                key={category}
                bodyKey={pageKey}
                title={pageTitle}
                environment={
                  environment ? (
                    <EnvironmentPicker pick={environment} onPick={pickEnvironment} />
                  ) : undefined
                }
                kind={kind}
                tab={tab}
                tabs={tabsShown ? tabs : undefined}
                onTab={showTab}
                ownHeader={ownHeader}
              >
                <SettingsGateOpen.Provider value={gateOpen}>
                  <FoundSetting.Provider value={found}>
                    <SettingsOpenTab.Provider value={openTab}>
                      <SettingsOwnHeader.Provider value={setOwnHeader}>
                        <SettingsPageChosen.Provider value={chosen}>
                          <EnvironmentTarget.Provider
                            value={
                              environment?.shown.kind === "one"
                                ? environment.shown.id
                                : undefined
                            }
                          >
                            <EnvironmentScope id={environmentScope}>
                              <Page />
                            </EnvironmentScope>
                          </EnvironmentTarget.Provider>
                        </SettingsPageChosen.Provider>
                      </SettingsOwnHeader.Provider>
                    </SettingsOpenTab.Provider>
                  </FoundSetting.Provider>
                </SettingsGateOpen.Provider>
              </SettingsPage>
            </SettingsGroupSurface.Provider>
          </div>
        </main>
        <div ref={placeLayers} className="settings-layers" data-settings-layers />
      </div>
    </PortalContainerProvider>
  )
}

const tabButtonId = (tab: SettingsTabId) => `settings-tab-${tab}`

function SettingsPage({
  title,
  bodyKey,
  environment,
  kind,
  tab,
  tabs,
  onTab,
  ownHeader,
  children,
}: {
  ownHeader: boolean
  title: string
  bodyKey: string
  environment: ReactNode
  kind: SettingsCategoryKind
  tab: SettingsTabId
  tabs: readonly SettingsTab[] | undefined
  onTab: (tab: SettingsTab) => void
  children: ReactNode
}) {
  const [headerPlace, setHeaderPlace] = useState<HTMLElement | null>(null)
  return (
    <div className="settings-column settings-page" data-settings-kind={kind}>
      {ownHeader ? null : (
        <SettingsMasthead
          title={title}
          actions={
            <>
              {environment}
              <span ref={setHeaderPlace} className="settings-header-actions" />
            </>
          }
          headingId={settingsHeadingId}
        >
          {tabs ? <SettingsTabStrip tabs={tabs} selected={tab} onSelect={onTab} /> : null}
        </SettingsMasthead>
      )}
      <div
        key={bodyKey}
        id="settings-panel"
        className="settings-panel"
        role={tabs ? "tabpanel" : undefined}
        aria-labelledby={tabs ? tabButtonId(tab) : undefined}
      >
        <SettingsHeaderPlace.Provider value={headerPlace}>
          {children}
        </SettingsHeaderPlace.Provider>
      </div>
    </div>
  )
}

/**
 * Places the tab pill by measurement, written straight to the strip's style
 * so moving it is not a render. Only after the first placement does the pill
 * glide, so it never slides in from nowhere.
 */
function useSettingsTabPill(
  listRef: RefObject<HTMLDivElement | null>,
  selected: SettingsTabId,
  tabs: readonly SettingsTab[],
) {
  useLayoutEffect(() => {
    const list = listRef.current
    if (!list) return
    const place = () => {
      const current = list.querySelector<HTMLElement>('[aria-selected="true"]')
      if (!current) return
      list.style.setProperty("--settings-tab-x", `${current.offsetLeft}px`)
      list.style.setProperty("--settings-tab-w", `${current.offsetWidth}px`)
    }
    place()
    const frame = requestAnimationFrame(() => list.setAttribute("data-placed", ""))
    const observer = new ResizeObserver(place)
    observer.observe(list)
    for (const tab of list.querySelectorAll<HTMLElement>('[role="tab"]'))
      observer.observe(tab)
    return () => {
      cancelAnimationFrame(frame)
      observer.disconnect()
    }
  }, [listRef, selected, tabs])
}

/**
 * The tabs across the top of a category's page. One tab stop: the arrow keys,
 * Home, and End move between tabs and show each as it is reached.
 */
function SettingsTabStrip({
  tabs,
  selected,
  onSelect,
}: {
  tabs: readonly SettingsTab[]
  selected: SettingsTabId
  onSelect: (tab: SettingsTab) => void
}) {
  const listRef = useRef<HTMLDivElement>(null)
  useSettingsTabPill(listRef, selected, tabs)

  const onKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    const index = tabs.findIndex((tab) => tab.id === selected)
    const next =
      event.key === "ArrowRight"
        ? (index + 1) % tabs.length
        : event.key === "ArrowLeft"
          ? (index - 1 + tabs.length) % tabs.length
          : event.key === "Home"
            ? 0
            : event.key === "End"
              ? tabs.length - 1
              : -1
    const target = tabs[next]
    if (!target) return
    event.preventDefault()
    onSelect(target)
    listRef.current?.querySelector<HTMLElement>(`#${tabButtonId(target.id)}`)?.focus()
  }

  return (
    <div
      ref={listRef}
      className="settings-tabs"
      role="tablist"
      aria-label="Sections"
      onKeyDown={onKeyDown}
    >
      {tabs.map((item) => (
        <button
          key={item.id}
          id={tabButtonId(item.id)}
          type="button"
          role="tab"
          className="settings-tab"
          aria-selected={item.id === selected}
          aria-controls="settings-panel"
          tabIndex={item.id === selected ? 0 : -1}
          onClick={() => onSelect(item)}
        >
          {item.label}
        </button>
      ))}
    </div>
  )
}
