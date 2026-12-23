import process from "node:process"
import { text } from "node:stream/consumers"

import { ModalClient } from "modal"

import { answer } from "./answer"
import type { Asked } from "./ask"
import { refused } from "./refused"

async function answered(): Promise<unknown> {
  try {
    const asked = JSON.parse(await text(process.stdin)) as Asked
    const modal = new ModalClient({
      tokenId: asked.token.id,
      tokenSecret: asked.token.secret,
    })
    return { ok: await answer(modal, asked) }
  } catch (error) {
    return { error: refused(error) }
  }
}

const line = JSON.stringify(await answered())
process.stdout.write(line, () => process.exit(0))
