import { readFileSync, realpathSync } from "node:fs"
import { createRequire } from "node:module"
import { pathToFileURL } from "node:url"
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
import { NotReachedError, UndeclaredError } from "./api.ts"
import { personClients, type PersonClients } from "./people.ts"
import { readPermissions, workPermissions } from "./permissions.ts"
import type { Timer } from "./time.ts"
import { desktopHost, openHostPage } from "./host-window.ts"
import type { Windows } from "./window.ts"

export const MEMBER_GRANTS = [...readPermissions, ...workPermissions]

export const roleOf = (spec: PersonSpec): PersonRole => spec.role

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
  return specs ?? { owner: { role: "owner" } }
}

let tsxLoader: Promise<void> | undefined
let clientPackage: Promise<typeof import("@nessa/client/internal")> | undefined
type ProductShapes =
  typeof import("../../../packages/nessa-client/src/protocol/product-shape.ts") &
    Pick<
      typeof import("../../../packages/nessa-client/src/generated/product-shapes.ts"),
      "productMethodResults"
    >
let productShapes: Promise<ProductShapes> | undefined

function registerTsx(): Promise<void> {
  tsxLoader ??= (async () => {
    const tsx = realpathSync(createRequire(import.meta.url).resolve("tsx/esm/api"))
    const { register } = (await import(
      pathToFileURL(tsx).href
    )) as typeof import("tsx/esm/api")
    register()
  })()
  return tsxLoader
}

export async function loadClient() {
  clientPackage ??= registerTsx().then(() => import("@nessa/client/internal"))
  return clientPackage
}

export async function loadProductShapes() {
  productShapes ??= registerTsx().then(async () => ({
    ...(await import("../../../packages/nessa-client/src/protocol/product-shapes-at-once.ts")),
    ...(await import("../../../packages/nessa-client/src/protocol/product-shape.ts")),
    productMethodResults: (
      await import("../../../packages/nessa-client/src/generated/product-shapes.ts")
    ).productMethodResults,
  }))
  return productShapes
}

export async function connectPerson(
  gateway: GatewayEndpoint,
  instance: string,
  credential: string,
  surface: "panel" | "desktop" = "panel",
  reconnect: { readonly maxAttempts?: number } = {},
): Promise<PersonClient> {
  const { connectWindow, NessaClientConfig } = await loadClient()
  return connectWindow({
    stage: "ci",
    url: gateway.url.replace(/^http/, "ws"),
    role: "surface",
    surface: { kind: surface, instance },
    client: { id: instance, version: "0.1.0", platform: "node" },
    profile: "product",
    auth: { credential },
    config: new NessaClientConfig({ reconnect }),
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
  const result = await owner.organization.issueCredential({
    principal: { id: principalId, kind: "human", displayName: displayNameOf(name) },
    membership: {
      id: membershipId,
      principalId,
      organizationId: session.organizationId,
      role,
      state: "active",
    },
    expiresAtSeconds: null,
    grants: MEMBER_GRANTS.map((action) => ({
      action,
      resource: { organizationId: session.organizationId, id: session.gatewayId },
    })),
  })
  if (!("secret" in result) || typeof result.secret !== "string")
    throw new Error(`${name} was issued no secret`)
  return { principalId, membershipId, secret: result.secret }
}

export async function browserSignedIn(page: Page): Promise<number> {
  const at = new URL(page.url())
  const response = await page.request.post(new URL("/browser/check", at).href, {
    headers: { "x-nessa-browser": "1", origin: at.origin },
  })
  return response.status()
}

export async function signInPage(page: Page, link: string, timer: Timer): Promise<void> {
  await page.goto(link, {
    waitUntil: "domcontentloaded",
    timeout: 60_000,
  })
  const checked = () => browserSignedIn(page)
  const deadline = timer.now() + 30_000
  while ((await checked()) !== 204) {
    if (timer.now() > deadline)
      throw new Error("the login code did not sign the window in within 30 s")
    await timer.sleep(100)
  }
}

export async function signInWithToken(
  page: Page,
  origin: string,
  token: string,
  timer: Timer,
): Promise<void> {
  const response = await page.request.post(new URL("/browser/login", origin).href, {
    headers: {
      "x-nessa-browser": "1",
      origin,
      "content-type": "application/json",
    },
    data: { token },
  })
  if (response.status() !== 204)
    throw new Error(`browser login with token answered ${response.status()}`)
  await page.goto(new URL("/?gateway", origin).href, {
    waitUntil: "domcontentloaded",
    timeout: 60_000,
  })
  const deadline = timer.now() + 30_000
  while ((await browserSignedIn(page)) !== 204) {
    if (timer.now() > deadline)
      throw new Error("the token did not sign the window in within 30 s")
    await timer.sleep(100)
  }
}

export type PeopleOptions = {
  readonly worldId: string
  readonly gateway: GatewayEndpoint | undefined
  readonly specs: Readonly<Record<string, PersonSpec>>
  readonly windows: Windows
  readonly engines: readonly WindowEngine[]
  readonly host?: boolean
  readonly peopleWindow?: boolean
  readonly issuePerson?: (
    name: string,
    role: Exclude<PersonRole, "owner">,
  ) => Promise<{ readonly secret: string }>
  readonly connect?: (
    gateway: GatewayEndpoint,
    instance: string,
    credential: string,
    surface?: "panel" | "desktop",
  ) => Promise<PersonClient>
  readonly loginLink: () => Promise<string>
  readonly timer: Timer
}

export type People = {
  readonly people: Readonly<Record<string, Person>>
  issue(): Promise<void>
  gatewayExited(): void
  replicaExited(slot: string): void
  stop(): void
  drained(): Promise<void>
}

export function createPeople(options: PeopleOptions): People {
  const { gateway, specs } = options
  const connect = options.connect ?? connectPerson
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
  const clients: PersonClients<PersonClient> = personClients((name, connection) => {
    if (gateway === undefined) throw new NotReachedError(["world.local"])
    return connect(gateway, `${options.worldId}-${name}-${connection}`, secretOf(name))
  })
  const onReplicas = new Map<string, PersonClients<PersonClient>>()
  const onReplica = (slot: string): PersonClients<PersonClient> => {
    if (gateway === undefined) throw new NotReachedError(["world.local"])
    const replicas = gateway.replicas
    if (replicas === undefined) throw new NotReachedError(["world.pair"])
    if (!Object.hasOwn(replicas, slot))
      throw new Error(
        `the world has no replica ${slot}: it has ${Object.keys(replicas).join(", ")}`,
      )
    const held = onReplicas.get(slot)
    if (held !== undefined) return held
    const made = personClients((name, connection) =>
      connectPerson(
        { ...gateway, url: replicas[slot] },
        `${options.worldId}-${name}-${slot}-${connection}`,
        secretOf(name),
      ),
    )
    onReplicas.set(slot, made)
    return made
  }
  const apps: PersonClients<PersonClient> = personClients((name, connection) => {
    if (gateway === undefined) throw new NotReachedError(["world.local"])
    const credential =
      name === owner ? readFileSync(gateway.appTokenFile, "utf8").trim() : secretOf(name)
    return connectPerson(
      gateway,
      `${options.worldId}-${name}-app-${connection}`,
      credential,
      "desktop",
    )
  })
  const engineFor = (engine: WindowEngine | undefined): WindowEngine => {
    if (engine !== undefined) {
      if (!options.engines.includes(engine))
        throw new Error(
          `the world has no ${engine} window: declare needs: ["world.window.${engine}"] to open one`,
        )
      return engine
    }
    if (options.engines.length === 1) return options.engines[0]
    if (options.engines.length === 0)
      throw new Error(
        'the world has no window: declare needs: ["world.window.chromium"] (or webkit) to open one',
      )
    throw new Error(
      `the world has windows on ${options.engines.join(" and ")}: name the engine`,
    )
  }
  const people = Object.fromEntries(
    Object.entries(specs).map(([name, spec]): [string, Person] => {
      const role = roleOf(spec)
      const client = (choice: { readonly replica?: string } = {}) =>
        choice.replica === undefined
          ? clients.client(name)
          : onReplica(choice.replica).client(name)
      return [
        name,
        {
          name,
          role,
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
          async connect(connectOptions = {}) {
            if (!connectOptions.app) return clients.another(name)
            if (gateway === undefined) throw new NotReachedError(["world.local"])
            if (name !== owner && !options.peopleWindow)
              throw new UndeclaredError("people.window")
            return apps.another(name)
          },
          async app() {
            if (gateway === undefined) throw new NotReachedError(["world.local"])
            if (name !== owner && !options.peopleWindow)
              throw new UndeclaredError("people.window")
            return apps.client(name)
          },
          async window(engine, windowOptions = {}): Promise<Window> {
            if (gateway === undefined) throw new NotReachedError(["world.local"])
            const chosen = engineFor(engine)
            if (windowOptions.host === "desktop" && !options.host)
              throw new UndeclaredError("world.window.host")
            if (name !== owner && !options.peopleWindow)
              throw new UndeclaredError("people.window")
            if (windowOptions.host !== "desktop")
              return options.windows.open(
                chosen,
                async (page) =>
                  name === owner
                    ? signInPage(page, await options.loginLink(), options.timer)
                    : signInWithToken(
                        page,
                        new URL(gateway.url).origin,
                        secretOf(name),
                        options.timer,
                      ),
                windowOptions.userAgent
                  ? { userAgent: windowOptions.userAgent }
                  : undefined,
              )
            const credential =
              name === owner
                ? readFileSync(gateway.appTokenFile, "utf8").trim()
                : secretOf(name)
            const opened = await options.windows.open(
              chosen,
              (page) =>
                openHostPage(page, {
                  url: gateway.url,
                  credential,
                  engine: chosen,
                  keepsPagePolicy: windowOptions.keepsPagePolicy,
                }),
              {
                bypassCSP: !windowOptions.keepsPagePolicy,
                ...(windowOptions.userAgent
                  ? { userAgent: windowOptions.userAgent }
                  : {}),
              },
            )
            return { ...opened, host: desktopHost(opened.page) }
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
      const session = await ownerClient.connection.get()
      issued.set(owner, {
        principalId: session.principalId,
        membershipId: session.membershipId,
        secret: ownerSecret(),
      })
      for (const [name, spec] of Object.entries(specs)) {
        if (name === owner) continue
        const role = roleOf(spec)
        if (role === "owner") throw new Error(`${name} cannot be a second owner`)
        if (options.issuePerson !== undefined) {
          const { secret } = await options.issuePerson(name, role)
          issued.set(name, { principalId: "", membershipId: undefined, secret })
          try {
            const personClient = await clients.client(name)
            const personSession = await personClient.connection.get()
            issued.set(name, {
              principalId: personSession.principalId,
              membershipId: personSession.membershipId,
              secret,
            })
          } catch (error) {
            issued.delete(name)
            throw error
          }
        } else {
          issued.set(name, await issueCredential(ownerClient, session, name, role))
        }
      }
    },
    gatewayExited: () => {
      clients.gatewayExited()
      apps.gatewayExited()
    },
    replicaExited: (slot) => onReplicas.get(slot)?.gatewayExited(),
    stop: () => {
      clients.stop()
      apps.stop()
      for (const held of onReplicas.values()) held.stop()
    },
    drained: async () => {
      await Promise.all([
        clients.drained(),
        apps.drained(),
        ...[...onReplicas.values()].map((held) => held.drained()),
      ])
    },
  }
}
