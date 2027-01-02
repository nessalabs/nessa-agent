import assert from "node:assert/strict"
import { mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import type { AgentHandle, PersonClient } from "../src/api.ts"
import { newChat, preparedMessage } from "../src/client-steps.ts"
import { systemProcesses } from "../src/process.ts"
import { replyText, waitForTurn } from "./turns.ts"

export type Base = { readonly branch: string; readonly ownCopy: boolean }

export function repository(owner: string) {
  const processes = systemProcesses()
  const folder = realpathSync(mkdtempSync(join(tmpdir(), "nessa-eval-base-")))
  const gitIn = (at: string, ...args: readonly string[]) => {
    const ran = processes.run(
      "git",
      ["-C", at, "-c", "init.defaultBranch=main", ...args],
      {
        PATH: process.env.PATH ?? "",
        HOME: folder,
        GIT_AUTHOR_NAME: "eval",
        GIT_AUTHOR_EMAIL: "eval@example.com",
        GIT_COMMITTER_NAME: "eval",
        GIT_COMMITTER_EMAIL: "eval@example.com",
      },
      `eval-git-${owner}`,
    )
    assert.equal(ran.status, 0, `git ${args.join(" ")}: ${ran.stderr}`)
    return ran.stdout
  }
  const git = (...args: readonly string[]) => gitIn(folder, ...args)
  git("init", "-q")
  writeFileSync(join(folder, "a.txt"), "first\n")
  git("add", ".")
  git("commit", "-qm", "first")
  git("branch", "older")
  writeFileSync(join(folder, "a.txt"), "second\n")
  git("commit", "-qam", "second")
  return {
    folder,
    gitIn,
    commit: (files: Readonly<Record<string, string>>) => {
      for (const [name, text] of Object.entries(files))
        writeFileSync(join(folder, name), text)
      git("add", ".")
      git("commit", "-qm", "more")
    },
    deleteBranch: (name: string) => git("branch", "-D", name),
    publish: (remote: string) => {
      git("init", "-q", "--bare", remote)
      git("remote", "add", "origin", remote)
      git("push", "-qu", "origin", "main")
    },
    remove: () => rmSync(folder, { recursive: true, force: true }),
  }
}

export async function projectOf(
  client: PersonClient,
  folder: string,
  name = "Base eval",
): Promise<string> {
  const { items: agents } = await client.agents.list()
  const model = agents.find((each) => each.agent === "claude")?.defaultModel
  assert.ok(model, "the gateway offers claude with a model")
  const { project } = await client.projects.create({
    name,
    folder,
    agent: "claude",
    model,
    coordinator: false,
  })
  return project.projectId
}

export async function chatThatSaysItsFolder(
  client: PersonClient,
  claude: AgentHandle,
  asked: { readonly projectId: string; readonly base: Base },
  abort: AbortSignal,
): Promise<{ sessionId: string; folder: string }> {
  const { sessionId } = await newChat(client, asked)
  const folder = await folderSaidBy(client, claude, sessionId, abort)
  assert.ok(folder, "the agent says its folder")
  return { sessionId, folder }
}

export async function folderSaidBy(
  client: PersonClient,
  claude: AgentHandle,
  sessionId: string,
  abort: AbortSignal,
  text = "where are you?",
): Promise<string | undefined> {
  await claude.queueTurn({
    steps: [{ do: "text", chunks: ["cwd=${session.cwd}"] }, { do: "end" }],
  })
  await client.chat.send(await preparedMessage(sessionId, text))
  const { turn } = await waitForTurn(
    client,
    sessionId,
    new Set(),
    text,
    abort,
    "the turn that says its folder",
  )
  assert.equal(turn.status, "completed")
  return /cwd=(.+)/.exec(replyText(turn))?.[1]
}
