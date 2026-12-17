import { useState } from "react"
import { createRoot } from "react-dom/client"
import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../../../styles.css"
import {
  EnterpriseSettings,
  SharedWork,
  fixture,
  scenarios,
  type Place,
  type Scenario,
} from "../index"
import "./preview.css"

const params = new URLSearchParams(window.location.search)
const pick = <T extends string>(
  value: string | null,
  among: readonly T[],
  fallback: T,
): T => among.find((each) => each === value) ?? fallback

const views = ["home", "org", "other", "people", "share"] as const
type View = (typeof views)[number]

const tour: readonly {
  readonly label: string
  readonly scenario: Scenario
  readonly view: View
}[] = [
  { label: "On its own", scenario: "alone", view: "home" },
  { label: "Enterprise", scenario: "admin", view: "home" },
  { label: "Your organization", scenario: "admin", view: "org" },
  { label: "Another organization", scenario: "admin", view: "other" },
  { label: "People", scenario: "admin", view: "people" },
  { label: "Member", scenario: "member", view: "home" },
  { label: "Out of date", scenario: "stale", view: "home" },
  { label: "Share", scenario: "admin", view: "share" },
  { label: "Share, sharing off", scenario: "sharingOff", view: "share" },
  { label: "Share, out of date", scenario: "stale", view: "share" },
]

const placeOf = (view: View): Place =>
  view === "org"
    ? { page: "org", org: "org-nessa" }
    : view === "other"
      ? { page: "org", org: "org-orbit" }
      : view === "people"
        ? { page: "people" }
        : { page: "home" }

function Preview() {
  const bare = params.get("bare") === "1"
  const [at, setAt] = useState(() => ({
    scenario: pick(params.get("scenario"), scenarios, "admin"),
    view: pick(params.get("view"), views, "home"),
  }))
  const [dark, setDark] = useState(() =>
    document.documentElement.classList.contains("dark"),
  )
  const key = `${at.scenario}-${at.view}`
  return (
    <div data-surface="window" className="enterprise-preview">
      {bare ? null : (
        <nav className="enterprise-preview-tour" aria-label="Mock screens">
          {tour.map((stop) => (
            <button
              key={stop.label}
              type="button"
              data-here={
                stop.scenario === at.scenario && stop.view === at.view ? "" : undefined
              }
              onClick={() => setAt({ scenario: stop.scenario, view: stop.view })}
            >
              {stop.label}
            </button>
          ))}
          <button
            type="button"
            className="enterprise-preview-theme"
            onClick={() => {
              document.documentElement.classList.toggle("dark", !dark)
              setDark(!dark)
            }}
          >
            {dark ? "Light" : "Dark"}
          </button>
        </nav>
      )}
      <div className="enterprise-preview-column">
        {at.view === "share" ? (
          <SharedWork key={key} state={fixture(at.scenario)} workName="Atlas site" />
        ) : (
          <EnterpriseSettings
            key={key}
            initial={fixture(at.scenario)}
            place={placeOf(at.view)}
          />
        )}
      </div>
    </div>
  )
}

const root = document.getElementById("root")
if (root) createRoot(root).render(<Preview />)
