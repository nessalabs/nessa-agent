import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { TOLD, chatWith } from "../away-threads.ts"
import { reportChats } from "../linked-folder-chats.ts"
import { pretendBoxCloud } from "../pretend-box-cloud.ts"

const WHY = "The figures for the report are there."

export default story(
  {
    rule: "FOLDERLINK-011",
    scenario: "a-folder-here-from-a-box",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async (context) => {
    assert.ok(context.world.gateway)
    const { abort } = context
    const cloud = pretendBoxCloud(context.world.gateway.namespace, {
      ANTHROPIC_API_KEY: "sk-ant-made-up-0123456789-abcdef-0",
    })
    try {
      const chat = await chatWith(context, cloud.environment, {
        machineIdleSeconds: 60,
      })
      const { sharing } = chat.client
      const { projectId, folder, file, soon, placeOf, chatThere, use, begin, told } =
        await reportChats({
          chat,
          cloud,
          directory: context.world.gateway.directory,
          abort,
        })

      const first = await chatThere("Begin the report.")
      await begin(first, "Read the figures.", [
        use("early", { action: "read" }),
        use("asked", { action: "ask", path: folder, why: WHY }),
        use("read", { action: "read" }),
        use("changed", {
          action: "edit",
          oldText: "sold: 4",
          newText: "sold: 5",
          version: "${read.version}",
        }),
        use("late", {
          action: "edit",
          oldText: "sold: 5",
          newText: "sold: 6",
          version: "${read.version}",
        }),
        {
          do: "text",
          chunks: [TOLD, "${early.error} | ${changed.written} | ${late.error} first-end"],
        },
      ])
      const waiting = await waitFor(
        placeOf(first),
        (place) => place?.folderAsk != null,
        soon(),
        "the question to reach this computer",
      )
      assert.ok(waiting?.folderAsk)
      assert.equal(waiting.folderAsk.path, folder)
      assert.equal(waiting.folderAsk.why, WHY)
      assert.equal(readFileSync(file, "utf8"), "sold: 4\n")
      assert.deepEqual((await sharing.listLinkedFolders({ projectId })).items, [])
      await sharing.answerFolderAsk({ askId: waiting.folderAsk.askId, allow: true })
      const said = await told(first, "first-end")
      assert.match(said, /^folder_not_linked.* \| true \| file_changed/)
      assert.equal(readFileSync(file, "utf8"), "sold: 5\n")
      assert.deepEqual((await sharing.listLinkedFolders({ projectId })).items, [
        { path: folder },
      ])

      const second = await chatThere("Begin the summary.")
      await begin(second, "Read them too.", [
        use("read", { action: "read" }),
        { do: "text", chunks: [TOLD, "${read.content} second-end"] },
      ])
      assert.match(await told(second, "second-end"), /^sold: 5/)

      await sharing.removeLinkedFolder({ projectId, path: folder })
      await begin(second, "Once more.", [
        use("read", { action: "read" }),
        { do: "text", chunks: [TOLD, "${read.error} third-end"] },
      ])
      assert.match(await told(second, "third-end"), /^folder_not_linked/)
    } finally {
      await cloud.close()
    }
  },
)
