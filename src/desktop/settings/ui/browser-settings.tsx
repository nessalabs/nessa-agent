import { useEffect, useState } from "react"
import {
  browserProfile,
  hasNativeHost,
  type CookieHelperRow,
  type CookieHelperState,
} from "../../../host/window"
import { setting } from "../model/settings-catalogue"
import { ChoiceMenu } from "../../ui/choice-menu"
import {
  searchEngines,
  useSearchEngine,
  type SearchEngine,
} from "../../browser/search-engine"
import { customSearchTemplate } from "../../browser/browser-address"
import { signOutOfAllSites } from "../../browser/browser-session"
import { Group, ItemRow, RowAction } from "./settings-controls"

type SignInLabel = "kept" | "none"

const helperLabels: Record<CookieHelperState, string> = {
  ready: "Ready",
  missing: "Helper not found",
  failed: "Last run failed",
}

export function BrowserTab() {
  const native = hasNativeHost()
  const [engine, chooseEngine] = useSearchEngine()
  const [custom, setCustom] = useState(engine.id === "custom" ? engine.template : "")
  const [customOpen, setCustomOpen] = useState(engine.id === "custom")
  const [signIn, setSignIn] = useState<SignInLabel>("kept")
  const [helpers, setHelpers] = useState<CookieHelperRow[]>([])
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
    void browserProfile({ kind: "helpers" }).then((answer) => {
      if (live && answer.kind === "helpers") setHelpers(answer.helpers)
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
    const answer = await signOutOfAllSites()
    setBusy(false)
    if (answer.kind === "wiped" || answer.kind === "noneSignedIn") setSignIn("none")
    else if (answer.kind === "refused") setError(answer.message)
  }

  return (
    <div data-browser-settings="">
      <Group title="Search">
        <ItemRow
          label={setting("search-with").label}
          setting="search-with"
          control={
            <ChoiceMenu
              tone="quiet"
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
          ) : null}
        </ItemRow>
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
        {helpers.map((helper) => (
          <ItemRow
            key={helper.hosts.join(" ")}
            label={helper.hosts.join(", ")}
            detail="Sign-in cookie helper"
            data-cookie-helper={helper.state}
            control={
              <span
                className="settings-value settings-cookie-helper-state"
                data-problem={helper.state === "ready" ? undefined : true}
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
