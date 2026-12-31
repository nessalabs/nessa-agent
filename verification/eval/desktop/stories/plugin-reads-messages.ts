import assert from "node:assert/strict"
import { join } from "node:path"
import { story } from "../../src/index.ts"
import { appWorld, installedApp } from "../apps.ts"
import { refusal } from "../conversations.ts"
import { madeUpMac } from "../text-messages.ts"

const MIA = { first: "Mia", last: "Chen", number: "+16045550142" }
const at = (minute: number) => new Date(Date.UTC(2026, 11, 30, 17, minute))

export default story(
  {
    rule: "APPRIGHT-022",
    scenario: "plugin-reads-messages",
    needs: ["world.local"],
    world: appWorld(),
  },
  async ({ world, people }) => {
    const mac = madeUpMac(MIA, [
      { id: "m1", text: "Lunch tomorrow?", at: at(1), unread: true },
      { id: "m2", text: "Yes, at noon", at: at(2), fromMe: true },
      { id: "m3", text: "See you there", at: at(3), unread: true },
    ])
    try {
      await world.server.restart({
        env: mac.env,
        whileStopped: async () => {
          const made = await world.server.run([
            ...["auth", "provision-surface", "--local"],
            ...["--surface-id", "another", "--grants", "messages.manage"],
          ])
          assert.equal(made.status, 0, made.stderr)
        },
      })
      const owner = await people.owner.app()
      const { app } = await installedApp(world, owner, "reader", [
        "messages.read.everywhere",
      ])
      const { app: other } = await installedApp(world, owner, "other", [
        "sessions.read.everywhere",
      ])

      assert.deepEqual(await app.messages.getAccess(), {})
      const found = await app.messages.findPeople({ text: "mia" })
      assert.deepEqual(
        found.items.map(({ name, addresses, last }) => [
          name,
          addresses.map(({ address }) => address),
          last?.unixMs,
        ]),
        [["Mia Chen", [MIA.number], at(3).getTime()]],
      )
      const talks = await app.messages.listTalks({ unread: true })
      assert.deepEqual(
        talks.items.map(({ talkId, name, unread }) => [talkId, name, unread]),
        [[mac.talkId, "Mia Chen", 2]],
      )
      const newest = await app.messages.list({ with: "Mia", limit: 2 })
      assert.deepEqual(
        newest.items.map(({ text, fromMe }) => [text, fromMe]),
        [
          ["Yes, at noon", true],
          ["See you there", false],
        ],
      )
      const before = await app.messages.list({
        with: "Mia",
        before: newest.next,
        since: "2026-12-30",
        until: "2026-12-30 23:59",
      })
      assert.deepEqual(
        before.items.map(({ text, from }) => [text, from?.name]),
        [["Lunch tomorrow?", "Mia Chen"]],
      )
      assert.equal(before.next, undefined)

      const terminal = await people.owner.client()
      assert.deepEqual(await terminal.messages.getAccess(), {})
      const another = join(world.server.namespace, "auth", "surfaces", "another.token")
      const refused = await world.server.run([
        ...["call", "messages.getAccess", "--params", "{}"],
        ...["--credential-file", another],
      ])
      assert.notEqual(refused.status, 0)
      assert.match(refused.stderr, /not_allowed/)

      assert.equal(await refusal(other.messages.getAccess()), "not_allowed")
      assert.equal(await refusal(other.messages.list({ with: "Mia" })), "not_allowed")
      assert.equal(
        await refusal(app.messages.list({ with: "Nobody at all" })),
        "messages_nobody_found",
      )
    } finally {
      mac.remove()
    }
  },
)
