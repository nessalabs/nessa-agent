import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { test } from "node:test"
import { lockSignIn, type SignInAsked } from "../desktop/sign-in-answer.ts"
import { repoRoot } from "./capabilities.ts"

type LockSignIn = {
  readonly kind: string
  readonly input: SignInAsked & {
    readonly answer: string
    readonly oneTimeSecret: string
  }
  readonly output: string
}

test("the stand-in cloud locks an answer the way the contract does", () => {
  const vectors = join(repoRoot, "crates/nessa-cloud-contract/generated/vectors.json")
  const { keys } = JSON.parse(readFileSync(vectors, "utf8")) as {
    keys: { makes: readonly LockSignIn[] }
  }
  const cases = keys.makes.filter(({ kind }) => kind === "lock_sign_in")
  assert.ok(cases.length > 0)
  for (const { input, output } of cases)
    assert.equal(
      lockSignIn(input, input.answer, Buffer.from(input.oneTimeSecret, "base64url")),
      output,
    )
})
