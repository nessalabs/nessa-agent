import assert from "node:assert/strict"
import { randomBytes } from "node:crypto"
import { readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { systemProcesses } from "../src/process.ts"
import { runTurn } from "../desktop/artifacts.ts"
import { chatThatSaysItsFolder, projectOf, repository } from "./chats-with-a-base.ts"

type Client = Parameters<typeof runTurn>[0]
type Agent = Parameters<typeof runTurn>[1]

export async function ordersOnAServer(
  name: string,
  server: string,
  client: Client,
  agent: Agent,
  abort: AbortSignal,
) {
  const processes = systemProcesses()
  const runs = (address: string, sql: string) => {
    const args = ["-X", "-At", "-v", "ON_ERROR_STOP=1", "-c", sql, address]
    const env = { PATH: process.env.PATH ?? "" }
    const ran = processes.run("psql", args, env, `eval-psql-${name}`)
    assert.equal(ran.status, 0, `${sql}: ${ran.stderr}`)
    return ran.stdout.trim()
  }
  const database = `eval_shop_${randomBytes(5).toString("hex")}`
  const project = new URL(server)
  project.pathname = `/${database}`
  runs(server, `create database ${database}`)
  runs(
    project.href,
    "create table orders (id int, status text); insert into orders values (1, 'new')",
  )
  const { folder, commit, remove } = repository(name)
  commit({ ".gitignore": ".env\n" })
  writeFileSync(join(folder, ".env"), `DATABASE_URL=${project.href}\n`)
  const projectId = await projectOf(client, folder)
  const addressIn = (place: string) =>
    readFileSync(join(place, ".env"), "utf8").trim().replace("DATABASE_URL=", "")
  const names = () => {
    const like = `datname like '${database}%' order by datname`
    return runs(server, `select datname from pg_database where ${like}`).split("\n")
  }
  return {
    folder,
    database,
    names,
    statusIn: (place: string) =>
      runs(addressIn(place), "select status from orders where id = 1"),
    chat: () =>
      chatThatSaysItsFolder(
        client,
        agent,
        { projectId, base: { branch: "main", ownCopy: true } },
        abort,
      ),
    agentMakesIt: async (sessionId: string, status: string) => {
      const sql = `update orders set status = '${status}' where id = 1`
      const steps = [
        {
          do: "run",
          title: "Change the order",
          script: `. ./.env && psql -X -v ON_ERROR_STOP=1 -c "${sql}" "$DATABASE_URL"`,
          save: "changed",
        },
      ]
      await runTurn(client, agent, sessionId, `Make it ${status}.`, steps, "Done.", abort)
    },
    remove: () => {
      for (const one of names())
        runs(server, `drop database if exists "${one}" with (force)`)
      remove()
    },
  }
}
