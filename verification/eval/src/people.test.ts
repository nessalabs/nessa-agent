import assert from "node:assert/strict"
import { describe, test } from "node:test"
import { NotReachedError } from "./api.ts"
import { person } from "./fixtures.ts"
import { personClients, WorldStopping } from "./people.ts"
import { createPeople } from "./person.ts"
import { realTimer } from "./time.ts"

type Fake = {
  readonly id: number
  readonly person: string
  closed: boolean
  close(): void
}

function connector() {
  let next = 0
  const waiting: { readonly person: string; land(): Fake; fail(error: Error): void }[] =
    []
  const made: Fake[] = []
  const connect = (person: string) =>
    new Promise<Fake>((resolve, reject) => {
      waiting.push({
        person,
        land: () => {
          next += 1
          const client: Fake = {
            id: next,
            person,
            closed: false,
            close() {
              this.closed = true
            },
          }
          made.push(client)
          resolve(client)
          return client
        },
        fail: reject,
      })
    })
  const settle = () => new Promise((resolve) => setImmediate(resolve))
  return { connect, waiting, made, settle }
}

describe("person clients (PersonClients model)", () => {
  test("two asks while one connect is in flight join it: one client per person per gateway run", async () => {
    const fake = connector()
    const clients = personClients(fake.connect)
    const first = clients.client("ada")
    const second = clients.client("ada")
    await fake.settle()
    assert.equal(fake.waiting.length, 1)
    fake.waiting[0].land()
    assert.equal(await first, await second)
    assert.equal(await clients.client("ada"), await first)
    assert.equal(fake.waiting.length, 1)
  })

  test("a connect that lands after a gateway exit is closed, never handed out, and the ask connects again to the new run", async () => {
    const fake = connector()
    const clients = personClients(fake.connect)
    const asked = clients.client("ada")
    await fake.settle()
    clients.gatewayExited()
    const stale = fake.waiting[0].land()
    await fake.settle()
    assert.equal(stale.closed, true)
    assert.equal(fake.waiting.length, 2)
    const fresh = fake.waiting[1].land()
    assert.equal(await asked, fresh)
    assert.equal(fresh.closed, false)
  })

  test("a gateway exit closes every open client, and the next ask connects a new one", async () => {
    const fake = connector()
    const clients = personClients(fake.connect)
    const asked = clients.client("ada")
    await fake.settle()
    const old = fake.waiting[0].land()
    assert.equal(await asked, old)
    clients.gatewayExited()
    assert.equal(old.closed, true)
    const again = clients.client("ada")
    await fake.settle()
    const fresh = fake.waiting[1].land()
    assert.equal(await again, fresh)
  })

  test("the stop closes open clients, refuses new asks, waits for a connect in flight and closes it when it lands", async () => {
    const fake = connector()
    const clients = personClients(fake.connect)
    const open = clients.client("ada")
    await fake.settle()
    const held = fake.waiting[0].land()
    await open
    const late = clients.client("bob")
    await fake.settle()
    let stopped = false
    clients.stop()
    const stopping = clients.drained().then(() => {
      stopped = true
    })
    assert.equal(held.closed, true)
    await assert.rejects(clients.client("ada"), WorldStopping)
    await fake.settle()
    assert.equal(stopped, false)
    const landed = fake.waiting[1].land()
    await stopping
    assert.equal(landed.closed, true)
    await assert.rejects(late, WorldStopping)
  })

  test("a connect that fails after a gateway exit is retried against the new run, not handed to the check as an error", async () => {
    const fake = connector()
    const clients = personClients(fake.connect)
    const asked = clients.client("ada")
    await fake.settle()
    clients.gatewayExited()
    fake.waiting[0].fail(new Error("connection refused"))
    await fake.settle()
    assert.equal(fake.waiting.length, 2)
    const fresh = fake.waiting[1].land()
    assert.equal(await asked, fresh)
  })

  test("a failed connect is forgotten, so the next ask connects again", async () => {
    const fake = connector()
    const clients = personClients(fake.connect)
    const failed = clients.client("ada")
    await fake.settle()
    fake.waiting[0].fail(new Error("refused"))
    await assert.rejects(failed, /refused/)
    const again = clients.client("ada")
    await fake.settle()
    assert.equal(fake.waiting.length, 2)
    const client = fake.waiting[1].land()
    assert.equal(await again, client)
  })
  test("another connection is the person's own, never the cached one; the stop closes it, a stop mid-connect closes it as it lands, and drained waits for it", async () => {
    const fake = connector()
    const clients = personClients(fake.connect)
    const cached = clients.client("ada")
    await fake.settle()
    fake.waiting[0].land()
    const own = clients.another("ada")
    await fake.settle()
    const landed = fake.waiting[1].land()
    assert.notEqual(await own, await cached)
    assert.equal(await own, landed)
    const late = clients.another("ada")
    await fake.settle()
    clients.stop()
    assert.ok(landed.closed)
    let drained = false
    const draining = clients.drained().then(() => (drained = true))
    await fake.settle()
    assert.equal(drained, false)
    const lateClient = fake.waiting[2].land()
    await assert.rejects(late, WorldStopping)
    await draining
    assert.ok(lateClient.closed)
    await assert.rejects(clients.another("ada"), WorldStopping)
  })
  test("another connection that lands after a gateway exit is closed and the ask connects again to the new run", async () => {
    const fake = connector()
    const clients = personClients(fake.connect)
    const own = clients.another("ada")
    await fake.settle()
    clients.gatewayExited()
    const stale = fake.waiting[0].land()
    await fake.settle()
    assert.ok(stale.closed)
    assert.equal(fake.waiting.length, 2)
    const fresh = fake.waiting[1].land()
    assert.equal(await own, fresh)
    assert.equal(fresh.closed, false)
    clients.gatewayExited()
    assert.ok(fresh.closed)
  })
})

describe("a person's client on one replica", () => {
  const crowd = (replicas?: Readonly<Record<string, string>>) =>
    createPeople({
      worldId: "w",
      gateway: {
        url: "http://127.0.0.1:1",
        ownerTokenFile: "/nonexistent/owner.token",
        appTokenFile: "/nonexistent/app.token",
        directory: "/nonexistent",
        namespace: "/nonexistent/ns",
        ...(replicas === undefined ? {} : { replicas }),
      },
      specs: { owner: person({ role: "owner" }) },
      windows: undefined as never,
      engines: [],
      loginLink: async () => "",
      timer: realTimer(),
    })

  test("a world of one gateway does not reach a replica client", async () => {
    await assert.rejects(
      async () => crowd().people.owner.client({ replica: "a" }),
      (error: unknown) =>
        error instanceof NotReachedError && error.missing.includes("world.pair"),
    )
  })

  test("a slot the pair does not have is refused by name, listing the slots it has", async () => {
    await assert.rejects(
      async () =>
        crowd({ a: "http://127.0.0.1:1", b: "http://127.0.0.1:2" }).people.owner.client({
          replica: "c",
        }),
      /no replica c: it has a, b/,
    )
  })
})

describe("non-owner windows (people.window)", () => {
  test("a non-owner window or app without people.window declared throws UndeclaredError", async () => {
    const { UndeclaredError } = await import("./api.ts")
    const crowd = createPeople({
      worldId: "w",
      gateway: {
        url: "http://127.0.0.1:1",
        ownerTokenFile: "/nonexistent/owner.token",
        appTokenFile: "/nonexistent/app.token",
        directory: "/nonexistent",
        namespace: "/nonexistent/ns",
      },
      specs: { owner: person({ role: "owner" }), ada: person() },
      windows: undefined as never,
      engines: ["chromium"],
      peopleWindow: false,
      loginLink: async () => "",
      timer: realTimer(),
    })
    await assert.rejects(
      crowd.people.ada.window("chromium"),
      (error: unknown) =>
        error instanceof UndeclaredError && error.capability === "people.window",
    )
    await assert.rejects(
      crowd.people.ada.app(),
      (error: unknown) =>
        error instanceof UndeclaredError && error.capability === "people.window",
    )
  })

  test("issuePerson records hosted principalId and membershipId on success and rolls back placeholder on failure", async () => {
    const { mkdtempSync, rmSync, writeFileSync } = await import("node:fs")
    const { tmpdir } = await import("node:os")
    const { join } = await import("node:path")
    const dir = mkdtempSync(join(tmpdir(), "eval-people-issue-"))
    const ownerTokenFile = join(dir, "owner.token")
    writeFileSync(ownerTokenFile, "owner-secret")
    const gateway = {
      url: "http://127.0.0.1:1",
      ownerTokenFile,
      appTokenFile: join(dir, "app.token"),
      directory: dir,
      namespace: dir,
    }
    const fakeClient = (principalId: string, membershipId: string, failSession = false) =>
      ({
        calls: {
          connection: {
            get: async () => {
              if (failSession) throw new Error("session lookup failed")
              return {
                principalId,
                membershipId,
                gatewayId: "gw-1",
                organizationId: "org-1",
              }
            },
          },
        },
        close() {},
      }) as never

    try {
      const ok = createPeople({
        worldId: "w",
        gateway,
        specs: { owner: person({ role: "owner" }), ada: person({ role: "admin" }) },
        windows: undefined as never,
        engines: [],
        issuePerson: async () => ({ secret: "hosted-token-ada" }),
        connect: async (_gw, _instance, credential) =>
          credential === "owner-secret"
            ? fakeClient("user_owner", "mem_owner")
            : fakeClient("ext_principal_ada", "mem_ada"),
        loginLink: async () => "",
        timer: realTimer(),
      })
      await ok.issue()
      assert.equal(ok.people.ada.principalId, "ext_principal_ada")
      assert.equal(ok.people.ada.membershipId, "mem_ada")

      const broken = createPeople({
        worldId: "w",
        gateway,
        specs: { owner: person({ role: "owner" }), ada: person({ role: "admin" }) },
        windows: undefined as never,
        engines: [],
        issuePerson: async () => ({ secret: "hosted-token-ada" }),
        connect: async (_gw, _instance, credential) =>
          credential === "owner-secret"
            ? fakeClient("user_owner", "mem_owner")
            : fakeClient("ext_principal_ada", "mem_ada", true),
        loginLink: async () => "",
        timer: realTimer(),
      })
      await assert.rejects(broken.issue(), /session lookup failed/)
      assert.throws(() => broken.people.ada.principalId, /no principal yet/)
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  })

  test("signInWithToken rejects non-204 /browser/login and times out when /browser/check never returns 204", async () => {
    const { signInWithToken } = await import("./person.ts")
    let now = 0
    const fakeTimer = {
      now: () => now,
      sleep: async (ms: number) => {
        now += ms
      },
    }
    const page401 = {
      request: {
        post: async () => ({ status: () => 401 }),
      },
    } as never
    await assert.rejects(
      signInWithToken(page401, "http://127.0.0.1:1234", "bad-token", fakeTimer),
      /browser login with token answered 401/,
    )

    const pageTimeout = {
      url: () => "http://127.0.0.1:1234/?gateway",
      goto: async () => {},
      request: {
        post: async (url: string) => ({
          status: () => (url.endsWith("/browser/login") ? 204 : 401),
        }),
      },
    } as never
    await assert.rejects(
      signInWithToken(pageTimeout, "http://127.0.0.1:1234", "good-token", fakeTimer),
      /did not sign the window in within 30 s/,
    )
  })
})
