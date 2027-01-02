import { useContext, useEffect, useState } from "react"
import {
  browserProfile,
  hasNativeHost,
  type CookieHelperRow,
  type CookieHelperState,
} from "../../../host/window"
import type { CookieHelpersSource } from "../adapters/cookie-helpers-source"
import { setting } from "../model/settings-catalogue"
import {
  searchEngines,
  useSearchEngine,
  type SearchEngine,
} from "../../browser/search-engine"
import { customSearchTemplate } from "../../browser/browser-address"
import { useBrowserRuntime } from "../../browser/browser-runtime"
import { signedOut } from "../../browser/browser-session"
import { swipeRests, useSwipeRest } from "../../browser/swipe-rest"
import { isMac } from "../../adapters/platform"
import { Choice, Group, ItemRow, RowAction } from "./settings-controls"
import { CookieHelpersContext } from "./settings-wiring"

type SignInLabel = "kept" | "none"

export const helperLabels: Record<CookieHelperState, string> = {
  ready: "Ready",
  missing: "Helper not found",
  failed: "Last run failed",
}

export function helperReady(state: CookieHelperState): boolean {
  return state === "ready"
}

export type CookieHelpers =
  | { readonly kind: "absent" }
  | { readonly kind: "reading" }
  | { readonly kind: "unread" }
  | { readonly kind: "read"; readonly helpers: readonly CookieHelperRow[] }

const restingHelpers = (source: CookieHelpersSource | undefined): CookieHelpers =>
  source ? { kind: "reading" } : { kind: "absent" }

export function useCookieHelpers(): CookieHelpers {
  const source = useContext(CookieHelpersContext)
  const [held, setHeld] = useState(() => ({ source, helpers: restingHelpers(source) }))
  useEffect(() => {
    if (!source) return
    let live = true
    setHeld({ source, helpers: { kind: "reading" } })
    void source.read().then((answer) => {
      if (!live) return
      setHeld({
        source,
        helpers:
          answer.kind === "helpers"
            ? { kind: "read", helpers: answer.helpers }
            : { kind: "unread" },
      })
    })
    return () => {
      live = false
    }
  }, [source])
  return held.source === source ? held.helpers : restingHelpers(source)
}

export function BrowserTab() {
  const { session } = useBrowserRuntime()
  const native = hasNativeHost()
  const [engine, chooseEngine] = useSearchEngine()
  const [custom, setCustom] = useState(engine.id === "custom" ? engine.template : "")
  const [rest, chooseRest] = useSwipeRest()
  const [customOpen, setCustomOpen] = useState(engine.id === "custom")
  const [signIn, setSignIn] = useState<SignInLabel>("kept")
  const cookieHelpers = useCookieHelpers()
  const helpers = cookieHelpers.kind === "read" ? cookieHelpers.helpers : []
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState("")
  const shown = customOpen ? "custom" : engine.id

  useEffect(() => {
    if (!native) return
    let live = true
    void browserProfile({ kind: "signIns" }).then((answer) => {
      if (!live) return
      if (answer.kind === "noneSignedIn") setSignIn("none")
    })
    return () => {
      live = false
    }
  }, [native])

  function choose(id: SearchEngine["id"]) {
    setError("")
    if (id === "custom") {
      setCustomOpen(true)
      const template = customSearchTemplate(custom)
      if (template) chooseEngine({ id: "custom", template })
      return
    }
    setCustomOpen(false)
    chooseEngine({ id })
  }

  async function signOut() {
    setBusy(true)
    setError("")
    const answer = await session.signOutAll()
    setBusy(false)
    if (signedOut(answer) || answer.kind === "noneSignedIn") setSignIn("none")
    if (answer.kind === "refused") setError(answer.message)
  }

  return (
    <div data-browser-settings="">
      <Group title="Search">
        <ItemRow
          label={setting("search-with").label}
          setting="search-with"
          control={
            <Choice
              label={setting("search-with").label}
              value={shown}
              options={[
                ...searchEngines.map((entry) => ({ id: entry.id, label: entry.label })),
                { id: "custom", label: "Custom" },
              ]}
              onChange={choose}
            />
          }
        >
          {shown === "custom" ? (
            <input
              className="settings-input"
              aria-label="Custom search URL"
              placeholder="https://example.com/search?q=%s"
              spellCheck={false}
              value={custom}
              onChange={(event) => {
                const next = event.target.value
                setCustom(next)
                const template = customSearchTemplate(next)
                if (template) chooseEngine({ id: "custom", template })
              }}
            />
          ) : undefined}
        </ItemRow>
      </Group>
      <Group title="Swipe between pages">
        <ItemRow
          label={setting("swipe-rest").label}
          detail={setting("swipe-rest").detail}
          setting="swipe-rest"
          unavailable={!native || !isMac}
          control={
            <Choice
              label={setting("swipe-rest").label}
              value={rest}
              options={swipeRests.map(({ id, label }) => ({ id, label }))}
              onChange={chooseRest}
            />
          }
        />
      </Group>
      <Group title="Sign-ins">
        <ItemRow
          label={signIn === "none" ? "No sites signed in" : "Kept on this computer"}
          setting="browser-sign-out"
          unavailable={!native}
          control={
            <RowAction disabled={busy} onClick={() => void signOut()}>
              Sign out of all
            </RowAction>
          }
        />
        {helpers.map((helper, index) => (
          <ItemRow
            key={index}
            label={helper.hosts.join(", ")}
            detail="Sign-in cookie helper"
            data-cookie-helper={helper.state}
            control={
              <span
                className="settings-value settings-cookie-helper-state"
                data-problem={helperReady(helper.state) ? undefined : true}
              >
                {helperLabels[helper.state]}
              </span>
            }
          />
        ))}
        {error ? <p role="alert">{error}</p> : null}
      </Group>
    </div>
  )
}
