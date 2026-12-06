import type { RpcRequester } from "../application/session-port.js"
import { NessaRpcError } from "../application/rpc-error.js"
import {
  AwsSetupErrorCode,
  ProductMethod,
  type AwsProfilesResult,
  type AwsSetupForm,
  type AwsSetupGatewayResult,
  type AwsSetupReadResult,
  type AwsSetupResult,
  type AwsSetupView,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/**
 * Setting up a team gateway in the admin's own AWS account, on the gateway
 * that runs on the admin's computer. One setup is open at a time. Every
 * press names the setup it was made on; the gateway refuses
 * `aws_setup_moved_on` when that setup or its attempt is over. A press
 * answers at once with the setup as it then stands, and the work in AWS goes
 * on behind it: follow it with `read`.
 */
export type AwsSetupApi = {
  /** The AWS profiles on the gateway's computer. */
  profiles(): Promise<AwsProfilesResult>
  /** Open a setup for `profile`, leaving any earlier one. */
  begin(profile: string, region?: string): Promise<AwsSetupView>
  /** The open setup, `undefined` when none is open. */
  read(): Promise<AwsSetupView | undefined>
  /** Ask AWS for the change set of what is offered. `form` is for a first setup. */
  plan(seen: AwsSetupView, form?: AwsSetupForm): Promise<AwsSetupView>
  /** Leave the change set that is shown. */
  back(seen: AwsSetupView): Promise<AwsSetupView>
  /** Apply the change set that is shown. */
  approve(seen: AwsSetupView): Promise<AwsSetupView>
  /** Remove a stack whose first creation failed. */
  remove(seen: AwsSetupView): Promise<AwsSetupView>
  /** Look at the account again. */
  again(seen: AwsSetupView): Promise<AwsSetupView>
  /**
   * Where the team gateway answers: its https origin, absent while the stack
   * names none, and the public address to point the name at when the stack
   * made no DNS record for it.
   */
  gateway(seen: AwsSetupView): Promise<AwsSetupGatewayResult>
  /** Close the setup. AWS keeps whatever it was doing. */
  close(seen: AwsSetupView): Promise<void>
}

export function createAwsSetupApi(port: RpcRequester): AwsSetupApi {
  const session = checkedRequests(port)
  const at = (seen: AwsSetupView) => ({ setup: seen.setup, run: seen.run })
  const press = async (method: string, params: Record<string, unknown>) =>
    ((await session.request(method, params)) as AwsSetupResult).setup
  return {
    profiles: async () =>
      (await session.request(ProductMethod.CloudAwsProfiles, {})) as AwsProfilesResult,
    begin: (profile, region) =>
      press(ProductMethod.CloudAwsBegin, {
        profile,
        ...(region === undefined ? {} : { region }),
      }),
    read: async () =>
      ((await session.request(ProductMethod.CloudAwsRead, {})) as AwsSetupReadResult)
        .setup,
    plan: (seen, form) =>
      press(ProductMethod.CloudAwsPlan, {
        ...at(seen),
        ...(form === undefined ? {} : { form }),
      }),
    back: (seen) => press(ProductMethod.CloudAwsBack, at(seen)),
    approve: (seen) => press(ProductMethod.CloudAwsApprove, at(seen)),
    remove: (seen) => press(ProductMethod.CloudAwsRemove, at(seen)),
    again: (seen) => press(ProductMethod.CloudAwsAgain, at(seen)),
    gateway: async (seen) =>
      (await session.request(ProductMethod.CloudAwsGateway, {
        setup: seen.setup,
      })) as AwsSetupGatewayResult,
    close: async (seen) => {
      await session.request(ProductMethod.CloudAwsClose, { setup: seen.setup })
    },
  }
}

const refusals = new Set<string>(Object.values(AwsSetupErrorCode))

/** The typed reason an AWS setup call was refused, when this build knows it. */
export function awsSetupRefusal(error: unknown): AwsSetupErrorCode | undefined {
  return error instanceof NessaRpcError && refusals.has(error.code)
    ? (error.code as AwsSetupErrorCode)
    : undefined
}
