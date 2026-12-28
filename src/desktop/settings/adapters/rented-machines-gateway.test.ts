import { expect, it } from "vitest"
import { NessaRpcError } from "@nessa/client/internal"
import { rentedMachinesGateway } from "./rented-machines-gateway"

function refusedWith(code: string, details?: unknown) {
  const listComputeAccounts = () => Promise.reject(new NessaRpcError(code, code, details))
  const machines = { listComputeAccounts }
  return rentedMachinesGateway(() => Promise.resolve({ machines } as never)).accounts()
}

it("tells why the provider refused in its own words", async () => {
  const reason = "The card on file was declined."
  expect(await refusedWith("compute_account_refused", { reason })).toEqual({
    ok: false,
    refused: { refusal: "compute_account_refused", reason },
  })
})

it("tells no reason when the refusal holds none", async () => {
  expect(await refusedWith("compute_quota")).toEqual({
    ok: false,
    refused: { refusal: "compute_quota", reason: undefined },
  })
  expect(await refusedWith("something_else")).toEqual({ ok: false, refused: {} })
})
