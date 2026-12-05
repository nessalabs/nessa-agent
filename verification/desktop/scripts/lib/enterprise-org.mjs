import { CannotRun } from "./cli.mjs"
import { connectApp } from "./gateway-stack.mjs"

export const ORG = Object.freeze({
  people: Object.freeze({
    admin: "user_ada",
    alice: "user_alice",
    bob: "user_bob",
    carol: "user_carol",
  }),
  teams: Object.freeze({
    red: Object.freeze({ name: "Red", members: ["alice", "bob"], key: "team" }),
    blue: Object.freeze({ name: "Blue", members: ["carol"], key: "org-fallback" }),
  }),
  projects: Object.freeze({
    red: Object.freeze(["red", "Red project"]),
    blue: Object.freeze(["blue", "Blue project"]),
  }),
  chats: Object.freeze({
    redClaude: Object.freeze(["red", "claude"]),
    redCodex: Object.freeze(["red", "codex"]),
    blueClaude: Object.freeze(["blue", "claude"]),
  }),
  shares: Object.freeze({
    redToCarolRead: Object.freeze(["redClaude", "carol", "read"]),
  }),
  connectors: Object.freeze({ redGithub: Object.freeze(["red", "github-app"]) }),
  personal: Object.freeze({ aliceGithub: Object.freeze(["alice", "github"]) }),
})

export const MEMBER_GRANTS = ["server.read", "conversation.read", "conversation.write"]

export function membershipOf(principalId) {
  return `${principalId}-membership`
}

export function seedPlan(org = ORG) {
  const writes = []
  for (const [team, spec] of Object.entries(org.teams))
    writes.push({ kind: "group", team, name: spec.name })
  for (const [person, principalId] of Object.entries(org.people))
    if (person !== "admin") writes.push({ kind: "person", person, principalId })
  for (const [team, spec] of Object.entries(org.teams))
    for (const person of spec.members) writes.push({ kind: "member", team, person })
  for (const [project, [team, name]] of Object.entries(org.projects))
    writes.push({ kind: "project", project, team, name })
  return writes
}

async function ensureGroup(admin, name) {
  const listed = await admin.groups.list()
  const found = listed.groups.find((group) => group.name === name)
  if (found) return found.id
  const root = listed.groups[0]
  const made = await admin.groups.create(listed.revision, root.id, name)
  return made.groupId
}

async function ensurePerson(admin, principalId, { organizationId, gatewayId }, issued) {
  if (issued.has(principalId)) return issued.get(principalId)
  const result = await admin.credentials.issue({
    principal: { id: principalId, kind: "human" },
    membership: {
      id: membershipOf(principalId),
      principalId,
      organizationId,
      role: "member",
      state: "active",
    },
    expiresAt: null,
    grants: MEMBER_GRANTS.map((action) => ({
      action,
      resource: { organizationId, id: gatewayId },
    })),
  })
  if (typeof result.secret !== "string")
    throw new CannotRun(`${principalId} was issued no secret`)
  issued.set(principalId, result.secret)
  return result.secret
}

async function ensureMember(admin, groupId, membershipId) {
  const { revision } = await admin.groups.list()
  await admin.groups.addMember(revision, groupId, membershipId).catch((error) => {
    if (error?.code !== "group_already_member") throw error
  })
}

export async function seedOrg(
  admin,
  provider,
  {
    gateway,
    instance,
    agent,
    model,
    identity = "local",
    org = ORG,
    issued = new Map(),
    base = "",
  },
) {
  if (identity !== "local")
    throw new CannotRun(
      `enterpriseOrg: identity ${identity} needs P2-4's sign-in on this branch`,
    )
  const session = await admin.auth.session()
  const seeded = {
    deploymentId: session.gatewayId,
    organizationId: session.organizationId,
    url: gateway.url,
    people: {},
    teams: {},
    projects: {},
    orgKey: provider.key("org"),
    pending: ["team keys", "profiles", "chats", "shares", "connectors"],
  }
  const clients = []
  try {
    for (const write of seedPlan(org)) {
      if (write.kind === "group") {
        const groupId = await ensureGroup(admin, `${base}${write.name}`)
        seeded.teams[write.team] = {
          groupId,
          account: groupId,
          key: org.teams[write.team].key === "team" ? provider.key(write.team) : null,
        }
      } else if (write.kind === "person") {
        const secret = await ensurePerson(admin, write.principalId, session, issued)
        seeded.people[write.person] = {
          principalId: write.principalId,
          membershipId: membershipOf(write.principalId),
          async client() {
            const client = await connectApp(
              gateway,
              `${instance}-${write.person}`,
              secret,
            )
            clients.push(client)
            return client
          },
        }
      } else if (write.kind === "member") {
        await ensureMember(
          admin,
          seeded.teams[write.team].groupId,
          seeded.people[write.person].membershipId,
        )
      } else if (write.kind === "project") {
        const owner = { kind: "group", id: seeded.teams[write.team].groupId }
        const maker = seeded.people[org.teams[write.team].members[0]]
        const client = await maker.client()
        const name = `${base}${write.name}`
        const listed = await client.channels.list()
        const existing = listed.channels.find(
          (channel) => channel.name === name && channel.owner?.id === owner.id,
        )
        const made =
          existing ??
          (await client.channels.create({
            requestId: `enterprise-org-${base}${write.project}`,
            name,
            agent,
            model,
            coordinator: false,
            owner,
          }))
        seeded.projects[write.project] = {
          channelId: made.channelId,
          owner,
          madeBy: maker.principalId,
        }
      }
    }
  } catch (error) {
    for (const client of clients) client.close()
    throw error
  }
  seeded.admin = admin
  seeded.close = () => {
    for (const client of clients.splice(0)) client.close()
  }
  return seeded
}
