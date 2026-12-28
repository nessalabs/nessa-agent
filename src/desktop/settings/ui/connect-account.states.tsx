import type { Feature, State } from "@nessalabs/lightbox"
import type { BoatStatus } from "@nessa/client/internal"
import type { BoatGateway } from "../adapters/boat-gateway"
import type { RentedMachinesGateway } from "../adapters/rented-machines-gateway"
import ConnectAccount from "./connect-account"
import { BoatProvider, RentedMachinesProvider } from "./settings-wiring"

export default {
  title: "Settings/Connect an account",
  about:
    "What a plugin's page gets when it asks for an account: Boat's sign-in, a wait for the browser, a status that can't be read, and Lambda's key.",
  widths: [1280, 480],
} satisfies Feature

const never = () => new Promise<never>(() => undefined)

const boat = (read: BoatGateway["read"]): State => {
  const gateway: BoatGateway = {
    pollMs: 60_000,
    read,
    signIn: never,
    cancelSignIn: never,
    disconnect: never,
    open: () => undefined,
  }
  return {
    render: () => (
      <BoatProvider gateway={gateway}>
        <ConnectAccount service="boat" onDone={() => undefined} />
      </BoatProvider>
    ),
  }
}

const out: BoatStatus = { state: "disconnected", signInAvailable: true }

export const Boat = boat(async () => out)

export const BoatWaiting = boat(async () => ({
  ...out,
  signIn: { state: "waiting", url: "https://example.com/sign-in" },
}))

export const BoatUnread = boat(() => Promise.reject(new Error("away")))

const machines: RentedMachinesGateway = {
  accounts: async () => ({
    ok: true,
    value: {
      items: [{ cloud: "lambda", connected: false, endsMachinesItself: false }],
      complete: true,
    },
  }),
  connect: never,
  disconnect: never,
  groups: never,
  stop: never,
}

export const Lambda: State = {
  render: () => (
    <RentedMachinesProvider gateway={machines}>
      <ConnectAccount service="lambda" onDone={() => undefined} />
    </RentedMachinesProvider>
  ),
}
