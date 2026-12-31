import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { newChat, preparedMessage } from "../../src/client-steps.ts"
import { gateway, realCli, story, waitFor } from "../../src/index.ts"
import { isTurn, toolResults, withScriptedModel } from "../real-claude.ts"

const PROMPT = "where is the dark half?"
const PICTURE = Buffer.from(
  "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDACgcHiMeGSgjISMtKygwPGRBPDc3PHtYXUlkkYCZlo+AjIqgtObDoKrarYqMyP/L2u71////m8H////6/+b9//j/wAALCAAKABABAREA/8QAFQABAQAAAAAAAAAAAAAAAAAABgX/xAAUEAEAAAAAAAAAAAAAAAAAAAAA/9oACAEBAAA/AIpmGGb/2Q==",
  "base64",
)
const mediaType = "image/jpeg"

export default story(
  {
    rule: "ONSCREEN-036",
    scenario: "the-agent-gets-the-picture",
    needs: ["world.local", "agent.realCli"],
    world: {
      gateway: gateway.local(),
      agents: { claude: realCli.claude() },
    },
  },
  async ({ world, people, abort }) =>
    withScriptedModel(
      world,
      (request) =>
        isTurn(request) && request.text.includes(PROMPT) && toolResults(request) === 0
          ? {
              text: "Looking.",
              tools: [{ name: "mcp__nessa-agents__look_at_screen", input: {} }],
            }
          : { text: "On the left." },
      async (model) => {
        const client = await people.owner.app()
        const { sessionId } = await newChat(client, {
          agent: "claude",
          approvalMode: "full",
        })
        const looks: string[] = []
        client.on("window.screenAsked", ({ commandId, action }) => {
          looks.push(action.kind)
          void (async () => {
            const digest = `sha256:${createHash("sha256").update(PICTURE).digest("hex")}`
            const size = PICTURE.length
            const { ticket } = await client.sessions.beginAttachmentUpload({
              sessionId,
              digest,
              mediaType,
              size,
            })
            assert.ok(ticket)
            const bytes = new Blob([PICTURE], { type: mediaType })
            await client.files.upload({ ticket, mediaType, bytes })
            await client.window.answerScreen({
              commandId,
              outcome: "looked",
              picture: { digest, mediaType, size },
            })
          })()
        })
        await client.chat.send(
          await preparedMessage(sessionId, PROMPT, {
            screen: { app: "Preview", reach: "point" },
          }),
        )
        await waitFor(
          async () => {
            const { messages } = await client.sessions.get({ sessionId })
            return messages.find((each) => each.userText === PROMPT)
          },
          (turn) => turn?.status === "completed" || turn?.status === "failed",
          abort,
          "the turn that looks to end",
        )
        assert.deepEqual(looks, ["look"])
        const asked = model.seen().filter(isTurn)
        const heard = asked.map(({ body }) => JSON.stringify(body?.messages ?? []))
        assert.ok(
          heard.some((each) =>
            each.includes("In this turn you can take a picture of their screen"),
          ),
          "the agent is told what this message lets it use",
        )
        const looked = heard.find((each) => each.includes('"tool_result"'))
        assert.ok(looked, "the look is answered")
        assert.match(looked, /"type":"image"/, "the model gets the picture itself")
        assert.ok(looked.includes("thousandths"), "and how to count spots in it")
      },
      undefined,
      { ENABLE_TOOL_SEARCH: "true" },
    ),
)
