import { ReadFailure, TeamMark } from "../../../teams"
import { DesktopIcon } from "../../../ui/icons"
import {
  opensPage,
  type EnterpriseOrganization,
  type EnterprisePage as Page,
  type ViewLine,
} from "../model/enterprise-page"
import { AdminSections, InviteAction, JoinStart } from "./admin-sections"
import "../../../teams/ui/teams.css"
import "./enterprise.css"

const ago = (minutes: number) => (minutes < 1 ? "just now" : `${minutes} min ago`)

function viewText(view: ViewLine) {
  return view.kind === "fresh"
    ? `Updated ${ago(view.minutes)}`
    : `Sharing paused, not updated for ${view.minutes} min`
}

const roleText = { admin: "Admin", member: "Member" } as const

const stateText: Readonly<Record<EnterpriseOrganization["state"], string | null>> = {
  joined: null,
  leaving: "Leaving",
  left: "Left",
}

function Header({ name, meta }: { name: string; meta: string }) {
  return (
    <header className="teams-head enterprise-head">
      <div className="enterprise-title">
        <h2 className="teams-title">{name}</h2>
        <p className="enterprise-meta">{meta}</p>
      </div>
    </header>
  )
}

const staleText = "Couldn’t check for changes."

function StaleLine({ retry }: { retry: (() => void) | undefined }) {
  return retry ? <ReadFailure text={staleText} retry={retry} /> : null
}

function OrganizationRow({
  org,
  onOpen,
}: {
  org: EnterpriseOrganization
  onOpen: (organizationId: string) => void
}) {
  const state = stateText[org.state]
  const body = (
    <>
      <TeamMark name={org.name} />
      <span className="teams-row-text">
        <span className="teams-row-name">{org.name}</span>
      </span>
      <span className="teams-row-side">
        {org.yours ? <span>Yours</span> : null}
        {state ? <span>{state}</span> : null}
      </span>
    </>
  )
  return opensPage(org) ? (
    <div
      role="listitem"
      className="enterprise-row-item"
      data-organization={org.organizationId}
    >
      <button
        type="button"
        className="teams-item"
        onClick={() => onOpen(org.organizationId)}
      >
        {body}
        <DesktopIcon name="chevronRight" className="teams-chevron" />
      </button>
    </div>
  ) : (
    <div className="teams-item" role="listitem" data-organization={org.organizationId}>
      {body}
      <DesktopIcon
        name="chevronRight"
        className="teams-chevron enterprise-chevron-space"
        aria-hidden="true"
      />
    </div>
  )
}

export function EnterprisePage({
  page,
  onOpen,
  reread,
}: {
  page: Page
  onOpen: (organizationId: string) => void
  reread: () => void
}) {
  switch (page.kind) {
    case "reading":
      return <p className="settings-empty-line" role="status" />
    case "notConfigured":
      return (
        <div className="settings-empty" data-enterprise="not-configured">
          <DesktopIcon name="teams" />
          <p>This gateway isn’t set up for an enterprise yet.</p>
        </div>
      )
    case "noView":
      return (
        <ReadFailure text="Can’t reach the enterprise right now." retry={page.retry} />
      )
    case "failed":
      return <ReadFailure text="Couldn’t read the enterprise." retry={page.retry} />
    case "ofOne":
      return (
        <div className="teams-page enterprise-page" data-enterprise="of-one">
          <Header name={page.name} meta="Just this organization" />
          {page.stale ? <ReadFailure text={staleText} retry={page.stale} flush /> : null}
          {page.role === "admin" ? <JoinStart onJoined={reread} /> : null}
        </div>
      )
    case "enterprise": {
      const role = page.role ? `${roleText[page.role]} · ` : ""
      return (
        <div className="teams-page enterprise-page" data-enterprise="served">
          <Header name={page.name} meta={`${role}${viewText(page.view)}`} />
          <div className="teams-section">
            <div className="teams-section-head">
              <h3>Organizations</h3>
              {page.role === "admin" ? (
                <InviteAction revision={page.revision} reread={reread} />
              ) : null}
            </div>
            <div className="teams-card">
              <StaleLine retry={page.stale} />
              <div role="list" aria-label="Organizations">
                {page.organizations.map((org) => (
                  <OrganizationRow key={org.organizationId} org={org} onOpen={onOpen} />
                ))}
              </div>
              {page.complete ? null : (
                <p className="teams-empty">
                  {`Showing the first ${page.organizations.length}.`}
                </p>
              )}
            </div>
          </div>
          <AdminSections
            isAdmin={page.role === "admin"}
            organizations={page.organizations}
            revision={page.revision}
            reread={reread}
          />
        </div>
      )
    }
  }
}
