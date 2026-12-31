import assert from "node:assert/strict"
import { readdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { gateway, mock, story } from "../../src/index.ts"
import { chatThatSaysItsFolder, projectOf, repository } from "../chats-with-a-base.ts"
import { runTurn } from "../../desktop/artifacts.ts"

const CHANGE = `const { readFileSync } = require("node:fs")
const { DatabaseSync } = require("node:sqlite")
const address = /DATABASE_URL="?file:([^"\\n]+)/.exec(readFileSync(".env", "utf8"))[1]
const [status] = process.argv.slice(2)
const database = new DatabaseSync(address)
database.prepare("update orders set status = ? where id = 1").run(status)
console.log("at " + address)
`

export default story(
  {
    rule: "OWNDATA-005",
    scenario: "two-chats-side-by-side",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const claude = world.agent("claude")
    const { folder, commit, remove } = repository(world.id)
    commit({ ".gitignore": "*.db\n.env\nchange.cjs\n" })
    const project = new DatabaseSync(join(folder, "dev.db"))
    try {
      project.exec("pragma journal_mode = wal; create table orders (id, status)")
      project.exec("insert into orders values (1, 'new')")
      writeFileSync(
        join(folder, ".env"),
        `DATABASE_URL="file:${join(folder, "dev.db")}"\n`,
      )
      const statusIn = (place: string) => {
        const database = new DatabaseSync(join(place, "dev.db"), { readOnly: true })
        const row = database.prepare("select status from orders where id = 1").get()
        database.close()
        return row?.status
      }
      const projectId = await projectOf(client, folder)
      const chat = () =>
        chatThatSaysItsFolder(
          client,
          claude,
          { projectId, base: { branch: "main", ownCopy: true } },
          abort,
        )
      const chats = [await chat(), await chat()]
      const statuses = ["paid", "sent"]
      for (const [at, { sessionId, folder: worktree }] of chats.entries()) {
        assert.notEqual(worktree, folder)
        assert.equal(statusIn(worktree), "new")
        const status = statuses[at]!
        const steps = [
          { do: "write", path: "change.cjs", text: CHANGE },
          {
            do: "run",
            title: "Change the order",
            script: `'${process.execPath}' change.cjs ${status}`,
            save: "changed",
          },
        ]
        await runTurn(
          client,
          claude,
          sessionId,
          `Make it ${status}.`,
          steps,
          "Done.",
          abort,
        )
      }
      assert.deepEqual(
        chats.map(({ folder: worktree }) => statusIn(worktree)),
        statuses,
      )
      assert.equal(statusIn(folder), "new")
      for (const { folder: worktree } of chats) {
        const left = readdirSync(worktree)
        assert.deepEqual(
          left.filter((name) => name.startsWith(".nessa-copying-")),
          [],
        )
      }
    } finally {
      project.close()
      remove()
    }
  },
)
