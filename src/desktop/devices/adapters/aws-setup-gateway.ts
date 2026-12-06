/**
 * The AWS setup, for Devices › Add a cloud › AWS: `client.awsSetup` read
 * into answers the page can show. A refusal keeps the gateway's code, so the
 * page says why in its own words; anything else is "no answer".
 */
import {
  AwsSetupErrorCode,
  awsSetupRefusal,
  type AwsProfile,
  type AwsSetupApi,
  type AwsSetupForm,
  type AwsSetupView,
} from "@nessa/client"

export type AwsAnswer<T> =
  | { readonly ok: true; readonly value: T }
  | { readonly ok: false; readonly refusal?: AwsSetupErrorCode }

export interface AwsServed {
  readonly origin?: string
  readonly pointAt?: string
}

export interface AwsProfiles {
  readonly profiles: readonly AwsProfile[]
  readonly truncated: boolean
}

export interface AwsSetupGateway {
  /** How often an open page reads a setup the gateway is still working on. */
  readonly pollMs: number
  profiles(): Promise<AwsAnswer<AwsProfiles>>
  read(): Promise<AwsAnswer<AwsSetupView | undefined>>
  begin(profile: string, region?: string): Promise<AwsAnswer<AwsSetupView>>
  plan(seen: AwsSetupView, form?: AwsSetupForm): Promise<AwsAnswer<AwsSetupView>>
  back(seen: AwsSetupView): Promise<AwsAnswer<AwsSetupView>>
  approve(seen: AwsSetupView): Promise<AwsAnswer<AwsSetupView>>
  remove(seen: AwsSetupView): Promise<AwsAnswer<AwsSetupView>>
  again(seen: AwsSetupView): Promise<AwsAnswer<AwsSetupView>>
  /** Where the team gateway answers, and where its name must be pointed by hand. */
  served(seen: AwsSetupView): Promise<AwsAnswer<AwsServed>>
  close(seen: AwsSetupView): Promise<AwsAnswer<void>>
}

export function awsSetupGateway(options: {
  readonly connected: () => Promise<{ readonly awsSetup?: AwsSetupApi }>
  readonly pollMs?: number
}): AwsSetupGateway {
  async function answer<T>(run: (api: AwsSetupApi) => Promise<T>): Promise<AwsAnswer<T>> {
    try {
      const api = (await options.connected()).awsSetup
      if (!api) return { ok: false, refusal: AwsSetupErrorCode.AwsSetupUnavailable }
      return { ok: true, value: await run(api) }
    } catch (error) {
      const refusal = awsSetupRefusal(error)
      return refusal === undefined ? { ok: false } : { ok: false, refusal }
    }
  }
  return {
    pollMs: options.pollMs ?? 2_000,
    profiles: () => answer((api) => api.profiles()),
    read: () => answer((api) => api.read()),
    begin: (profile, region) => answer((api) => api.begin(profile, region)),
    plan: (seen, form) => answer((api) => api.plan(seen, form)),
    back: (seen) => answer((api) => api.back(seen)),
    approve: (seen) => answer((api) => api.approve(seen)),
    remove: (seen) => answer((api) => api.remove(seen)),
    again: (seen) => answer((api) => api.again(seen)),
    served: (seen) => answer((api) => api.gateway(seen)),
    close: (seen) => answer((api) => api.close(seen)),
  }
}
