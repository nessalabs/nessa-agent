import {
  AwsSetupErrorCode,
  refusalCode,
  type AwsProfile,
  type AwsSetupForm,
  type AwsSetupView,
  type ClientGroups,
} from "@nessa/client/internal"

export type AwsAnswer<T> =
  | { readonly ok: true; readonly value: T }
  | { readonly ok: false; readonly refusal?: AwsSetupErrorCode }

export interface AwsServed {
  readonly origin?: string
  readonly pointAt?: string
  readonly recorded?: boolean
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
  served(seen: AwsSetupView): Promise<AwsAnswer<AwsServed>>
  close(seen: AwsSetupView): Promise<AwsAnswer<void>>
}

export type AwsSetupCalls = Pick<ClientGroups, "machines">

const refusals: readonly string[] = Object.values(AwsSetupErrorCode)

function refusalOf(error: unknown): AwsSetupErrorCode | undefined {
  const code = refusalCode(error)
  return code !== undefined && refusals.includes(code)
    ? (code as AwsSetupErrorCode)
    : undefined
}

const at = ({ setup, run }: AwsSetupView) => ({ setup, run })

export function awsSetupGateway(options: {
  readonly connected: () => Promise<AwsSetupCalls>
  readonly pollMs?: number
}): AwsSetupGateway {
  async function answer<T>(
    run: (machines: AwsSetupCalls["machines"]) => Promise<T>,
  ): Promise<AwsAnswer<T>> {
    try {
      return { ok: true, value: await run((await options.connected()).machines) }
    } catch (error) {
      const refusal = refusalOf(error)
      return refusal === undefined ? { ok: false } : { ok: false, refusal }
    }
  }
  const press = (
    run: (
      machines: AwsSetupCalls["machines"],
    ) => Promise<{ readonly setup: AwsSetupView }>,
  ) => answer(async (machines) => (await run(machines)).setup)
  return {
    pollMs: options.pollMs ?? 2_000,
    profiles: () => answer((machines) => machines.listAwsSetupProfiles()),
    read: () => answer(async (machines) => (await machines.getAwsSetup()).setup),
    begin: (profile, region) =>
      press((machines) =>
        machines.beginAwsSetup({ profile, ...(region === undefined ? {} : { region }) }),
      ),
    plan: (seen, form) =>
      press((machines) =>
        machines.planAwsSetup({ ...at(seen), ...(form === undefined ? {} : { form }) }),
      ),
    back: (seen) => press((machines) => machines.goBackAwsSetup(at(seen))),
    approve: (seen) => press((machines) => machines.approveAwsSetup(at(seen))),
    remove: (seen) => press((machines) => machines.deleteAwsSetup(at(seen))),
    again: (seen) => press((machines) => machines.retryAwsSetup(at(seen))),
    served: ({ setup }) => answer((machines) => machines.getAwsSetupGateway({ setup })),
    close: ({ setup }) =>
      answer(async (machines) => {
        await machines.closeAwsSetup({ setup })
      }),
  }
}
