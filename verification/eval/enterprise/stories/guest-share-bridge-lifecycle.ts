import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { join } from "node:path"
import {
  gateway,
  mock,
  nessaClient,
  story,
  waitFor,
  waitForDirectorySync,
  type HostedIdentityProvider,
} from "../../src/index.ts"
import { gatewayExecutable } from "../../src/gateway-env.ts"
import { repoRoot } from "../../src/capabilities.ts"
import { realTimer } from "../../src/time.ts"
import {
  linkGatewayToOrg,
  startOrgRelay,
  startPersonalGateway,
  writeNativeConfig,
  type OrgRelay,
  type PersonalGateway,
} from "../guest-topology.ts"
import { signInHostedSession, type HostedSession } from "../hosted-window.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const BRIDGE_TIMEOUT_MS = 60_000
const CALL_TIMEOUT_MS = 30_000

let currentIdp: HostedIdentityProvider | undefined

function refusalOf(promise: Promise<unknown>): Promise<string> {
  return promise.then(
    () => "allowed",
    (error: { code?: string; cause?: { code?: string }; message?: string }) =>
      error.code ?? error.cause?.code ?? error.message ?? "refused",
  )
}

export default story(
  {
    rule: "VISIT-008",
    scenario: "guest-share-unchanged",
    needs: ["world.hosted", "agent.mock"],
    world: {
      gateway: gateway.hosted({
        onIdp: (handle) => {
          currentIdp = handle
        },
      }),
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, agents, seed, abort }) => {
    const gatewayBin = gatewayExecutable(undefined, process.env, repoRoot)

    let admin: HostedSession | undefined
    let owner: HostedSession | undefined
    let teammate: HostedSession | undefined
    let relay: OrgRelay | undefined
    let personal: PersonalGateway | undefined
    let laptop: PersonalGateway | undefined
    let stopReaches: (() => Promise<void>) | undefined

    try {
      assert.ok(world.gateway, "world has a hosted gateway")
      writeNativeConfig(world.gateway.namespace, "127.0.0.1:0")
      await world.server.restart()
      assert.ok(currentIdp, "hosted gateway exposed its identity provider")
      const idp = currentIdp
      const wallNow = () => world.clock.wallNow()
      const timer = realTimer()

      idp.member("user_admin", "admin")
      idp.member("user_owner", "member")
      idp.member("user_teammate", "member")
      await waitForDirectorySync(idp, timer)

      admin = await signInHostedSession(
        world.gateway.url,
        "user_admin",
        wallNow,
        "eval-guest",
      )
      owner = await signInHostedSession(
        world.gateway.url,
        "user_owner",
        wallNow,
        "eval-guest",
      )
      teammate = await signInHostedSession(
        world.gateway.url,
        "user_teammate",
        wallNow,
        "eval-guest",
      )

      const ownerId = owner.client.productSession!.principalId!
      const teammateId = teammate.client.productSession!.principalId!
      const teammateMembershipId = (await teammate.client.calls.connection.get())
        .membershipId

      const listedGroups = await admin.client.calls.organization.listGroups()
      const rootGroup = listedGroups.groups.find((group) => group.parentId === null)
      assert.ok(rootGroup, "root organization group exists")
      const createdGroup = await admin.client.calls.organization.createGroup({
        revision: listedGroups.revision,
        parentId: rootGroup.id,
        name: `guest-team-${seed}`,
      })
      const groupId = createdGroup.groupId
      await admin.client.calls.organization.addGroupMember({
        revision: (await admin.client.calls.organization.listGroups()).revision,
        groupId,
        membershipId: teammateMembershipId,
      })

      const keys = await owner.client.calls.organization.listKeys()
      relay = await startOrgRelay(
        gatewayBin,
        { PATH: process.env.PATH ?? "" },
        keys,
        abort,
      )
      const configPath = join(world.gateway.namespace, "config.json")
      personal = await startPersonalGateway(
        {
          executable: gatewayBin,
          instance: `guest-personal-${seed}`,
          configPath,
        },
        abort,
      )
      laptop = await startPersonalGateway(
        {
          executable: gatewayBin,
          instance: `guest-laptop-${seed}`,
          configPath,
        },
        abort,
      )

      const { gatewayKey } = await linkGatewayToOrg(
        personal.client,
        owner.client,
        ownerId,
        keys,
        relay.address,
      )
      await linkGatewayToOrg(
        laptop.client,
        teammate.client,
        teammateId,
        keys,
        relay.address,
      )

      const chatId = randomUUID()
      const hello = `guest-share hello ${seed}`
      await newChat(personal.client, {
        conversationId: chatId,
        agent: agents.codex.kind,
      })
      await agents.codex.queueTurn({
        steps: [{ do: "text", chunks: [`guest-share reply ${seed}`] }, { do: "end" }],
      })
      await sendText(personal.client, chatId, hello)
      await waitFor(
        async () => {
          const view = await personal!.client.calls.sessions.get({
            conversationId: chatId,
          })
          return view.messages.length > 0
        },
        (answered) => answered,
        AbortSignal.any([abort, AbortSignal.timeout(BRIDGE_TIMEOUT_MS)]),
        "personal chat to record opening turn",
      )

      const requestId = (what: string) => `gs-${seed}-${what}`
      const resource = { kind: "conversation" as const, id: chatId }
      const personSubject = {
        kind: "person" as const,
        id: teammateId,
        organizationId: keys.organizationId,
      }
      await personal.client.calls.sharing.setShare(
        { resource, subject: personSubject, access: "read" },
        { requestId: requestId("read") },
      )
      await owner.client.calls.sharing.createShareOffer(
        {
          gatewayKey,
          subject: { kind: "person", id: teammateId },
          title: "Personal Mac",
        },
        { requestId: requestId("offer") },
      )

      const { guestReaches } = await nessaClient()
      const views = new Map<
        string,
        { readonly shown: string; readonly session?: typeof personal.client }
      >()
      const reaches = guestReaches({
        org: teammate.client,
        laptop: laptop.client,
        connect: laptop.connectConfig(),
        changed: (key, view) => {
          if (view) views.set(key, view)
          else views.delete(key)
        },
      })
      stopReaches = () => reaches.stop()

      const readOffers = async () => {
        reaches.read(await teammate!.client.calls.sharing.listShareOffers())
      }
      await readOffers()

      const live = async (when: string) => {
        const found = await waitFor(
          async () => {
            const view = views.get(gatewayKey)
            return view?.shown === "live" ? (view.session ?? null) : null
          },
          (session) => session !== null,
          AbortSignal.any([abort, AbortSignal.timeout(BRIDGE_TIMEOUT_MS)]),
          `guest bridge to become live ${when}`,
        )
        assert.ok(found, `guest bridge live ${when}`)
        return found
      }

      let session = await live("initially")
      const readView = await session.calls.sessions.get({ conversationId: chatId })
      assert.ok(
        JSON.stringify(readView.messages ?? []).includes(hello),
        "teammate reads shared chat over guest bridge",
      )

      const remark = `guest comment ${seed}`
      assert.notEqual(
        await refusalOf(
          session.calls.sessions.addNote({
            conversationId: chatId,
            text: remark,
            delivery: "record_only",
          }),
        ),
        "allowed",
      )
      assert.notEqual(await refusalOf(sendText(session, chatId, remark)), "allowed")

      await personal.client.calls.sharing.setShare(
        { resource, subject: personSubject, access: "comment" },
        { requestId: requestId("comment") },
      )
      await waitFor(
        async () =>
          (await refusalOf(
            session.calls.sessions.addNote({
              conversationId: chatId,
              text: remark,
              delivery: "record_only",
            }),
          )) === "allowed",
        (allowed) => allowed,
        AbortSignal.any([abort, AbortSignal.timeout(CALL_TIMEOUT_MS)]),
        "comment share to allow teammate comment over bridge",
      )
      const kept = await waitFor(
        async () => {
          const view = await personal!.client.calls.sessions.get({
            conversationId: chatId,
          })
          return view.notes.find((note) => note.text === remark) ?? null
        },
        (note) => note !== null,
        AbortSignal.any([abort, AbortSignal.timeout(CALL_TIMEOUT_MS)]),
        "teammate comment to persist on personal gateway",
      )
      assert.ok(kept)
      assert.equal(kept.deliveryState, "recorded")

      const used = await personal.client.calls.sharing.setShare(
        { resource, subject: personSubject, access: "use" },
        { requestId: requestId("use") },
      )
      const drove = await waitFor(
        async () => {
          const answer = await refusalOf(
            sendText(session, chatId, `guest-share drive ${seed}`),
          )
          return answer === "allowed" || answer === "forbidden" ? answer : null
        },
        (answer) => answer !== null,
        AbortSignal.any([abort, AbortSignal.timeout(CALL_TIMEOUT_MS)]),
        "use share drive check on codex subscription",
      )
      assert.equal(drove, "forbidden")

      await personal.client.calls.sharing.revokeShare(
        { resource, subject: personSubject, expectedRevision: used.revision },
        { requestId: requestId("revoke") },
      )
      await waitFor(
        async () =>
          (await refusalOf(session.calls.sessions.get({ conversationId: chatId }))) !==
          "allowed",
        (stopped) => stopped,
        AbortSignal.any([abort, AbortSignal.timeout(CALL_TIMEOUT_MS)]),
        "revoked share to block bridge read",
      )

      const teamSubject = {
        kind: "group" as const,
        id: groupId,
        organizationId: keys.organizationId,
      }
      await personal.client.calls.sharing.setShare(
        { resource, subject: teamSubject, access: "read" },
        { requestId: requestId("team") },
      )
      await waitFor(
        async () =>
          (await refusalOf(session.calls.sessions.get({ conversationId: chatId }))) ===
          "allowed",
        (allowed) => allowed,
        AbortSignal.any([abort, AbortSignal.timeout(CALL_TIMEOUT_MS)]),
        "team share to allow teammate read over bridge",
      )

      await admin.client.calls.organization.removeGroupMember({
        revision: (await admin.client.calls.organization.listGroups()).revision,
        groupId,
        membershipId: teammateMembershipId,
      })
      const fresh = await teammate.client.calls.organization.attestGuest({
        gatewayKey,
        guestKey: (await laptop.client.calls.sharing.getGuestKey()).guestKey,
      })
      await laptop.client.calls.sharing.dialGuest({
        gatewayKey,
        statement: fresh.statement,
      })
      await waitFor(
        async () =>
          (await refusalOf(session.calls.sessions.get({ conversationId: chatId }))) !==
          "allowed",
        (blocked) => blocked,
        AbortSignal.any([abort, AbortSignal.timeout(CALL_TIMEOUT_MS)]),
        "removing teammate from team to block bridge read after refresh",
      )
      await admin.client.calls.organization.addGroupMember({
        revision: (await admin.client.calls.organization.listGroups()).revision,
        groupId,
        membershipId: teammateMembershipId,
      })

      personal.client.close()
      await personal.restart(async () => {
        await waitFor(
          async () => views.get(gatewayKey)?.shown === "away",
          (away) => away,
          AbortSignal.any([abort, AbortSignal.timeout(BRIDGE_TIMEOUT_MS)]),
          "guest reach to show away while personal gateway is stopped",
        )
      }, abort)
      session = await live("after personal gateway returned")

      await personal.client.calls.organization.unlink()
      await waitFor(
        async () => views.get(gatewayKey)?.shown === "ended",
        (ended) => ended,
        AbortSignal.any([abort, AbortSignal.timeout(BRIDGE_TIMEOUT_MS)]),
        "guest reach to show ended after personal gateway unlinks",
      )
      await readOffers()
      assert.equal(
        views.get(gatewayKey)?.shown,
        "ended",
        "re-reading offers does not restart an ended reach",
      )
    } finally {
      currentIdp = undefined
      await stopReaches?.().catch(() => {})
      await laptop?.close().catch(() => {})
      await personal?.close().catch(() => {})
      await relay?.close().catch(() => {})
      for (const session of [teammate, owner, admin]) {
        try {
          session?.client.close()
        } catch (error) {
          void error
        }
      }
    }
  },
)
