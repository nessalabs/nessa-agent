import type { AgentsListDetailsResult, AgentsListResult } from "@nessa/client/internal"
import described from "../../../protocol/defaults/agents-described.json"
import listed from "../../../protocol/defaults/agents-listed-fixture.json"
import { learnAgents } from "../../onboarding/model/onboarding"
import { agentForProvider } from "../model/composer-options"
import { catalogModels } from "../model/model-catalog"
import { modelCatalog } from "../workspace/adapters/listed-catalog"
import { useCallback, useRef, useState } from "react"
import { createRoot } from "react-dom/client"
import { NessaRpcError, type GroupView } from "@nessa/client/internal"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../styles.css"

import {
  ModelKeysSection,
  OwnerChoices,
  PeoplePage,
  ProfilesSection,
  ProjectAccess,
  TeamPage,
  TeamsList,
  teamTree,
  useInvites,
  type Invited,
  type OwnedWork,
  type OwnerChoice,
  type TeamOwner,
  type TeamPerson,
  type TeamModel,
  type TeamProfile,
  type WaitingInvite,
} from "./index"

learnAgents(described as AgentsListDetailsResult)

const groups: GroupView[] = [
  { groupId: "org", parentId: null, name: "Nessa Labs", memberCount: 14 },
  { groupId: "design", parentId: "org", name: "Design", memberCount: 7 },
  {
    groupId: "product-design",
    parentId: "design",
    name: "Product design",
    memberCount: 4,
  },
  { groupId: "brand", parentId: "design", name: "Brand", memberCount: 3 },
  { groupId: "motion", parentId: "brand", name: "Motion", memberCount: 2 },
  { groupId: "eng", parentId: "org", name: "Engineering", memberCount: 9 },
  { groupId: "platform", parentId: "eng", name: "Platform", memberCount: 4 },
  { groupId: "gateway", parentId: "platform", name: "Gateway", memberCount: 2 },
  { groupId: "desktop", parentId: "eng", name: "Desktop", memberCount: 3 },
  { groupId: "ops", parentId: "org", name: "Operations", memberCount: 2 },
]

const names = ["Saurav", "Arjun", "Mira", "Lena", "Jonas", "Priya", "Tomás"]

const people: TeamPerson[] = names.map((name, at) => ({
  principalId: `person-${at}`,
  membershipId: `membership-${at}`,
  name,
  displayName: name,
  revision: 1,
  admin: at < 2,
  you: at === 0,
}))

const extra: TeamPerson[] = ["Kofi", "Ines"].map((name, at) => ({
  principalId: `person-${names.length + at}`,
  membershipId: `membership-${names.length + at}`,
  name,
}))

const owned: OwnedWork[] = [
  { id: "atlas", name: "Atlas site", chats: 12, issues: 4 },
  { id: "icons", name: "Icon set", chats: 3, issues: 0 },
]

const choices: OwnerChoice[] = [
  { owner: { kind: "person", id: "person-0" }, name: "Just you" },
  { owner: { kind: "group", id: "design" }, name: "Design", people: 7, current: true },
  { owner: { kind: "group", id: "product-design" }, name: "Product design", people: 4 },
  { owner: { kind: "group", id: "ops" }, name: "Operations", people: 2, outside: true },
]

const profiles: TeamProfile[] = [
  {
    id: "pf_reviewer",
    name: "Reviewer",
    agent: "claude",
    model: "claude-opus-5",
    access: "ask",
    bound: 4,
  },
  {
    id: "pf_builder",
    name: "Builder",
    agent: "codex",
    model: "gpt-5.6-terra",
    access: "auto",
    bound: 1,
  },
  {
    id: "pf_drafter",
    name: "Drafter",
    agent: "codex",
    model: "gpt-5.6-sol",
    access: "ask",
    bound: 2,
  },
]

const catalogue = catalogModels(modelCatalog(listed as AgentsListResult))
const keyModels: readonly TeamModel[] = catalogue
  .filter((model) => model.modelId !== "gpt-5.6-sol")
  .map(({ provider, modelId, displayName }) => ({
    agent: agentForProvider(provider) ?? "",
    modelId,
    displayName,
  }))

const tree = teamTree(groups)

const NOW = 1_800_000_000
const DAY = 86_400

const waiting: readonly WaitingInvite[] = [
  { id: "inv_1", email: "kofi@nessalabs.com", role: "member", expiresAt: NOW + 13 * DAY },
  {
    id: "inv_2",
    email: "ines@nessalabs.com",
    role: "admin",
    expiresAt: NOW + 2 * DAY,
  },
]

function invitedAt(start: string | null, invites: readonly WaitingInvite[]): Invited {
  if (start === null) return { managed: false }
  return {
    managed: true,
    whole: true,
    invites:
      start === "provider"
        ? invites.map(({ id, email, role }) => ({ id, email, role }))
        : invites,
  }
}

const settle = () => new Promise<void>((resolve) => setTimeout(resolve, 600))

function Preview() {
  const view = new URLSearchParams(location.search).get("view") ?? "list"
  const [teamId, setTeamId] = useState(
    new URLSearchParams(location.search).get("team") ?? "design",
  )
  const [owner, setOwner] = useState<TeamOwner | undefined>(undefined)
  const start = new URLSearchParams(location.search).get("invites")
  const invites = useRef(start === "none" ? [] : waiting)
  const invitesShown = useInvites({
    now: NOW,
    read: useCallback(
      () =>
        start === "failed"
          ? Promise.reject(new Error("failed"))
          : Promise.resolve(invitedAt(start, invites.current)),
      [start],
    ),
    send: useCallback(
      (sent) =>
        settle().then(() => {
          const was = invites.current
          if (sent.kind === "withdraw") {
            invites.current = was.filter((invite) => invite.id !== sent.id)
            return
          }
          const { email, role, name } = sent.invite
          if (email.startsWith("mira@"))
            throw new NessaRpcError("person_standing_conflict", "already a member")
          invites.current = [
            ...was.filter((invite) => invite.email !== email),
            {
              id: `inv_${was.length + 3}`,
              email: email.toLowerCase(),
              role,
              ...(name ? { name } : {}),
              expiresAt: NOW + 14 * DAY,
            },
          ]
        }),
      [],
    ),
  })
  if (!tree) return null
  return (
    <div
      data-surface="window"
      style={{ height: "100%", overflowY: "auto", background: "var(--background)" }}
    >
      <div style={{ maxWidth: 640, margin: "0 auto", padding: "56px 28px 40px" }}>
        {view === "list" ? (
          <TeamsList
            tree={tree}
            ownedCounts={
              new Map([
                ["design", 2],
                ["eng", 5],
              ])
            }
            onOpen={() => {}}
          />
        ) : null}
        {view === "team" ? (
          <TeamPage
            tree={tree}
            teamId={teamId}
            people={{ kind: "read", value: { people, complete: true } }}
            owned={teamId === "design" ? owned : []}
            onOpenTeam={(id) => setTeamId(id ?? "design")}
            everyone={{ kind: "read", value: [...people, ...extra] }}
            onChange={(change) =>
              change.kind === "delete" && teamId === "design"
                ? settle().then(() => {
                    throw new NessaRpcError("group_owns_resources", "owns work")
                  })
                : settle()
            }
            profiles={
              <ProfilesSection
                profiles={{
                  kind: "read",
                  value: {
                    revision: 1,
                    profiles: teamId === "design" ? profiles : [],
                    models: keyModels,
                  },
                }}
                catalogue={catalogue}
                onChange={settle}
              />
            }
            modelKeys={
              <ModelKeysSection
                keys={{
                  kind: "read",
                  value: { revision: 1, keys: [], fallsBackToOrganization: false },
                }}
                refusalCode={() => undefined}
                onChange={settle}
              />
            }
          />
        ) : null}
        {view === "people" ? (
          <PeoplePage
            people={{ kind: "read", value: people }}
            invites={invitesShown}
            onChange={settle}
            placeAction={(action) => (
              <div style={{ alignSelf: "flex-end", marginBottom: 12 }}>{action}</div>
            )}
          />
        ) : null}
        {view === "access" ? (
          <ProjectAccess
            projectName="Atlas site"
            choices={choices}
            people={{ kind: "read", value: { people, complete: true } }}
            onMove={settle}
          />
        ) : null}
        {view === "owner" ? (
          <OwnerChoices
            label="Who should own it?"
            choices={choices}
            picked={owner}
            onPick={setOwner}
          />
        ) : null}
      </div>
    </div>
  )
}

const root = document.getElementById("root")
if (root) createRoot(root).render(<Preview />)
