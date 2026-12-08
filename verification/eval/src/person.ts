import { readFileSync } from "node:fs"
import type { Page } from "playwright"
import type {
  GatewayEndpoint,
  Person,
  PersonClient,
  PersonRole,
  PersonSpec,
  Window,
  WindowEngine,
} from "./api.ts"
import { NotReachedError } from "./api.ts"
import { personClients, type PersonClients } from "./people.ts"
import type { Timer } from "./time.ts"
import type { Windows } from "./window.ts"

export const MEMBER_GRANTS = ["server.read", "conversation.read", "conversation.write"]

export function roleOf(spec: PersonSpec): PersonRole {
  return spec.role ?? (spec.admin ? "admin" : "member")
}

export function ownerOf(specs: Readonly<Record<string, PersonSpec>>): string {
  const owners = Object.entries(specs).filter(([, spec]) => roleOf(spec) === "owner")
  if (owners.length !== 1)
    throw new Error(
      `a world has exactly one owner, not ${owners.length}: give one person role "owner"`,
    )
  return owners[0][0]
}

export function defaultPeople(
  specs: Readonly<Record<string, PersonSpec>> | undefined,
): Readonly<Record<string, PersonSpec>> {
  if (specs === undefined) return { owner: { admin: true, role: "owner" } }
  if (Object.keys(specs).length === 1 && !Object.values(specs).some(isOwnerSpec)) {
    const [[name, spec]] = Object.entries(specs)
    if (spec.role === undefined && spec.admin)
      return { [name]: { ...spec, role: "owner" } }
  }
  return specs
}

const isOwnerSpec = (spec: PersonSpec) => roleOf(spec) === "owner"

let clientPackage: Promise<typeof import("@nessa/client")> | undefined

async function loadClient() {
  clientPackage ??= (async () => {
    const { register } = await import("tsx/esm/api")
    register()
    return import("@nessa/client")
  })()
  return clientPackage
}

export async function connectPerson(
  gateway: GatewayEndpoint,
  instance: string,
  credential: string,
): Promise<PersonClient> {
  const { NessaClient } = await loadClient()
  return NessaClient.connect({
    stage: "ci",
    url: gateway.url.replace(/^http/, "ws"),
    role: "surface",
    surface: { kind: "panel", instance },
    client: { id: instance, version: "0.1.0", platform: "node" },
    profile: "product",
    auth: { credential },
  })
}

export const displayNameOf = (name: string) =>
  `${name.charAt(0).toUpperCase()}${name.slice(1)}`

export const principalOf = (name: string) => `user_eval_${name}`

export const membershipOf = (principalId: string) => `${principalId}-membership`

export type Issued = {
  readonly principalId: string
  readonly membershipId: string | undefined
  readonly secret: string
}

export type OwnerSession = {
  readonly gatewayId: string
  readonly organizationId: string
}

export async function issueCredential(
  owner: PersonClient,
  session: OwnerSession,
  name: string,
  role: Exclude<PersonRole, "owner">,
): Promise<Issued> {
  if (role === "admin") throw new NotReachedError(["world.hosted"])
  const principalId = principalOf(name)
  const membershipId = membershipOf(principalId)
  const result = await owner.credentials.issue({
    principal: { id: principalId, kind: "human", displayName: displayNameOf(name) },
    membership: {
      id: membershipId,
      principalId,
      organizationId: session.organizationId,
      role,
      state: "active",
    },
    expiresAt: null,
    grants: MEMBER_GRANTS.map((action) => ({
      action,
      resource: { organizationId: session.organizationId, id: session.gatewayId },
    })),
  })
  if (!("secret" in result) || typeof result.secret !== "string")
    throw new Error(`${name} was issued no secret`)
  return { principalId, membershipId, secret: result.secret }
}

export async function signInPage(
  page: Page,
  gateway: GatewayEndpoint,
  client: PersonClient,
  timer: Timer,
): Promise<void> {
  const minted = await client.credentials.loginCode()
  await page.goto(`${gateway.url}/#login=${minted.code}`, {
    waitUntil: "domcontentloaded",
    timeout: 60_000,
  })
  const checked = () =>
    page.evaluate(
      async () =>
        (
          await fetch("/browser/check", {
            method: "POST",
            headers: { "x-nessa-browser": "1" },
          })
        ).status,
    )
  const deadline = timer.now() + 30_000
  while ((await checked()) !== 204) {
    if (timer.now() > deadline)
      throw new Error("the login code did not sign the window in within 30 s")
    await timer.sleep(100)
  }
}

export type PeopleOptions = {
  readonly worldId: string
  readonly gateway: GatewayEndpoint | undefined
  readonly specs: Readonly<Record<string, PersonSpec>>
  readonly windows: Windows
  readonly engines: readonly WindowEngine[]
  readonly timer: Timer
}

export type People = {
  readonly people: Readonly<Record<string, Person>>
  issue(): Promise<void>
  gatewayExited(): void
  stop(): Promise<void>
}

export function createPeople(options: PeopleOptions): People {
  const { gateway, specs } = options
  const issued = new Map<string, Issued>()
  const owner = gateway === undefined ? undefined : ownerOf(specs)
  const ownerSecret = () => {
    if (gateway === undefined) throw new NotReachedError(["world.local"])
    return readFileSync(gateway.ownerTokenFile, "utf8").trim()
  }
  const secretOf = (name: string) => {
    if (name === owner) return ownerSecret()
    if (!Object.hasOwn(specs, name))
      throw new Error(`the world has no person named ${name}`)
    const held = issued.get(name)
    if (held === undefined) throw new Error(`${name} has no credential yet`)
    return held.secret
  }
  const clients: PersonClients<PersonClient> = personClients((name) => {
    if (gateway === undefined) throw new NotReachedError(["world.local"])
    return connectPerson(gateway, `${options.worldId}-${name}`, secretOf(name))
  })
  const engineFor = (engine: WindowEngine | undefined): WindowEngine => {
    if (engine !== undefined) {
      if (!options.engines.includes(engine))
        throw new NotReachedError([`world.window.${engine}`])
      return engine
    }
    if (options.engines.length === 1) return options.engines[0]
    if (options.engines.length === 0) throw new NotReachedError(["world.window.chromium"])
    throw new Error(
      `the world has windows on ${options.engines.join(" and ")}: name the engine`,
    )
  }
  const people = Object.fromEntries(
    Object.entries(specs).map(([name, spec]): [string, Person] => {
      const role = roleOf(spec)
      const client = () => clients.client(name)
      return [
        name,
        {
          name,
          role,
          admin: role !== "member",
          get principalId() {
            const held = issued.get(name)
            if (held === undefined)
              throw new Error(
                `${name} has no principal yet: declare people in the world to sign them in at start`,
              )
            return held.principalId
          },
          get membershipId() {
            return issued.get(name)?.membershipId
          },
          async request(path, init = {}) {
            if (gateway === undefined) throw new NotReachedError(["world.local"])
            const headers = new Headers(init.headers)
            headers.set("authorization", `Bearer ${secretOf(name)}`)
            return fetch(`${gateway.url}${path}`, { ...init, headers })
          },
          client,
          async window(engine): Promise<Window> {
            if (gateway === undefined) throw new NotReachedError(["world.local"])
            const chosen = engineFor(engine)
            if (name !== owner) throw new NotReachedError(["people.window"])
            const signedIn = await client()
            return options.windows.open(chosen, (page) =>
              signInPage(page, gateway, signedIn, options.timer),
            )
          },
        },
      ]
    }),
  )
  return {
    people,
    async issue() {
      if (owner === undefined) return
      const ownerClient = await clients.client(owner)
      const session = await ownerClient.auth.session()
      issued.set(owner, {
        principalId: session.principalId,
        membershipId: session.membershipId,
        secret: ownerSecret(),
      })
      for (const [name, spec] of Object.entries(specs)) {
        if (name === owner) continue
        const role = roleOf(spec)
        if (role === "owner") throw new Error(`${name} cannot be a second owner`)
        issued.set(name, await issueCredential(ownerClient, session, name, role))
      }
    },
    gatewayExited: () => clients.gatewayExited(),
    async stop() {
      await clients.stop()
    },
  }
}
