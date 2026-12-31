import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { runTurn } from "../desktop/artifacts.ts"
import { chatThatSaysItsFolder, projectOf, repository } from "./chats-with-a-base.ts"

const CHANGE = `const { readFileSync } = require("node:fs")
const { DatabaseSync } = require("node:sqlite")
const address = /DATABASE_URL="?file:([^"\\n]+)/.exec(readFileSync(".env", "utf8"))[1]
const [status] = process.argv.slice(2)
const database = new DatabaseSync(address)
database.prepare("update orders set status = ? where id = 1").run(status)
console.log("at " + address)
`

type Client = Parameters<typeof runTurn>[0]
type Agent = Parameters<typeof runTurn>[1]

export async function ordersInADatabase(
  name: string,
  client: Client,
  agent: Agent,
  abort: AbortSignal,
) {
  const { folder, commit, remove } = repository(name)
  commit({ ".gitignore": "*.db\n.env\nchange.cjs\n" })
  const project = new DatabaseSync(join(folder, "dev.db"))
  project.exec("pragma journal_mode = wal; create table orders (id, status)")
  project.exec("insert into orders values (1, 'new')")
  writeFileSync(join(folder, ".env"), `DATABASE_URL="file:${join(folder, "dev.db")}"\n`)
  const projectId = await projectOf(client, folder)
  return {
    folder,
    project,
    statusIn: (place: string) => {
      const database = new DatabaseSync(join(place, "dev.db"), { readOnly: true })
      const row = database.prepare("select status from orders where id = 1").get()
      database.close()
      return row?.status
    },
    chat: () =>
      chatThatSaysItsFolder(
        client,
        agent,
        { projectId, base: { branch: "main", ownCopy: true } },
        abort,
      ),
    agentMakesIt: async (sessionId: string, status: string) => {
      const steps = [
        { do: "write", path: "change.cjs", text: CHANGE },
        {
          do: "run",
          title: "Change the order",
          script: `'${process.execPath}' change.cjs ${status}`,
          save: "changed",
        },
      ]
      await runTurn(client, agent, sessionId, `Make it ${status}.`, steps, "Done.", abort)
    },
    remove: () => {
      project.close()
      remove()
    },
  }
}
