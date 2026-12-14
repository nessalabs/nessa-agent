import assert from "node:assert/strict"
import type { ModelCallRecord } from "./fake-model-probe.ts"

export type SmokeAnswer = {
  readonly status: number
  readonly providerRequestId: string | null
  readonly credential: string | null
  readonly token: string | null
}

export function smokeTurn(prefix: string) {
  return {
    steps: [
      { do: "model", stream: true, save: "smoke" },
      { do: "credential", save: "token" },
      {
        do: "text",
        chunks: [
          prefix,
          "status=${smoke.status} provider=${smoke.responseId} credential=${smoke.credential} token=${token}",
        ],
      },
      { do: "end" },
    ],
  }
}

export function parseSmokeAnswer(
  prefix: string,
  parts: readonly { readonly text?: string }[] | undefined,
): SmokeAnswer | null {
  const text = JSON.stringify(parts ?? [])
  const at = text.indexOf(prefix)
  if (at < 0) return null
  const tail = text.slice(at)
  return {
    status: Number(/status=(\d+)/.exec(tail)?.[1] ?? Number.NaN),
    providerRequestId: /provider=(req_fake_\d+)/.exec(tail)?.[1] ?? null,
    credential: /credential=([0-9a-f]{16}|none)/.exec(tail)?.[1] ?? null,
    token: /token=([A-Za-z0-9._-]+)/.exec(tail)?.[1] ?? null,
  }
}

function claimsOf(token: string | null): { readonly turn?: string } | null {
  const [, body] = (token ?? "").split(".")
  try {
    return JSON.parse(Buffer.from(body ?? "", "base64url").toString("utf8")) as {
      readonly turn?: string
    }
  } catch {
    return null
  }
}

export function assertSmokeAnswer(
  answer: SmokeAnswer | null,
  seen: readonly ModelCallRecord[],
  expected: { readonly account: string; readonly execution: string },
): SmokeAnswer {
  assert.ok(answer, "smoke turn reported a model answer")
  assert.equal(answer.status, 200)
  assert.ok(
    answer.token?.startsWith("nt1."),
    `turn token starts with nt1.: ${answer.token}`,
  )
  assert.equal(claimsOf(answer.token)?.turn, expected.execution)
  const upstream = seen.find(
    (record) => record.providerRequestId === answer.providerRequestId,
  )
  assert.ok(upstream, `fake provider saw ${answer.providerRequestId}`)
  assert.equal(upstream.credential, "known")
  assert.equal(upstream.account, expected.account)
  if (upstream.fingerprint && answer.credential) {
    assert.notEqual(
      upstream.fingerprint.slice(0, 12),
      answer.credential.slice(0, 12),
      "agent's own credential never reached the provider",
    )
  }
  return answer
}
