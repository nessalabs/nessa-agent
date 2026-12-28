import {
  AWS_SETUP_POLL_MS,
  AWS_SIGN_IN_OPENING_POLL_MS,
  AWS_SIGN_IN_POLL_MS,
} from "./aws-setup-defaults"
import {
  AwsSetupErrorCode,
  refusalAmong,
  type AwsProfile,
  type AwsRegion,
  type AwsSetupForm,
  type AwsSetupSizes,
  type AwsSetupView,
  type AwsSignInView,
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
  readonly items: readonly AwsProfile[]
  readonly truncated: boolean
  readonly regions: readonly AwsRegion[]
}

export interface AwsSignInGateway {
  readonly timeZone: string
  readonly pollMs: number
  readonly openingPollMs: number
  read(): Promise<AwsAnswer<AwsSignInView | undefined>>
  begin(region: string, startUrl?: string): Promise<AwsAnswer<AwsSignInView>>
  renew(profile: string): Promise<AwsAnswer<AwsSignInView>>
  choose(
    seen: AwsSignInView,
    account: string,
    role?: string,
  ): Promise<AwsAnswer<AwsSignInView>>
  cancel(seen: AwsSignInView): Promise<AwsAnswer<AwsSignInView>>
  open(url: string): void
}

export interface AwsSetupGateway {
  readonly pollMs: number
  readonly signIn: AwsSignInGateway
  profiles(): Promise<AwsAnswer<AwsProfiles>>
  read(): Promise<AwsAnswer<AwsSetupView | undefined>>
  begin(profile: string, region?: string): Promise<AwsAnswer<AwsSetupView>>
  template(sizes?: AwsSetupSizes): Promise<AwsAnswer<string>>
  plan(seen: AwsSetupView, form?: AwsSetupForm): Promise<AwsAnswer<AwsSetupView>>
  back(seen: AwsSetupView): Promise<AwsAnswer<AwsSetupView>>
  approve(seen: AwsSetupView): Promise<AwsAnswer<AwsSetupView>>
  remove(seen: AwsSetupView): Promise<AwsAnswer<AwsSetupView>>
  again(seen: AwsSetupView): Promise<AwsAnswer<AwsSetupView>>
  served(seen: AwsSetupView): Promise<AwsAnswer<AwsServed>>
  close(seen: AwsSetupView): Promise<AwsAnswer<void>>
}

export type AwsSetupCalls = Pick<ClientGroups, "machines">

const refusalOf = refusalAmong(AwsSetupErrorCode)

const at = ({ setup, run }: AwsSetupView) => ({ setup, run })

export function awsSetupGateway(options: {
  readonly connected: () => Promise<AwsSetupCalls>
  readonly pollMs?: number
  readonly timeZone: string
  readonly openInBrowser: (url: string) => void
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
  const sign = (
    run: (
      machines: AwsSetupCalls["machines"],
    ) => Promise<{ readonly signIn: AwsSignInView }>,
  ) => answer(async (machines) => (await run(machines)).signIn)
  return {
    pollMs: options.pollMs ?? AWS_SETUP_POLL_MS,
    signIn: {
      timeZone: options.timeZone,
      pollMs: AWS_SIGN_IN_POLL_MS,
      openingPollMs: AWS_SIGN_IN_OPENING_POLL_MS,
      read: () => answer(async (machines) => (await machines.getAwsSignIn()).signIn),
      begin: (region, startUrl) =>
        sign((machines) =>
          machines.beginAwsSignIn({
            region,
            ...(startUrl === undefined ? {} : { startUrl }),
          }),
        ),
      renew: (profile) => sign((machines) => machines.renewAwsSignIn({ profile })),
      choose: ({ attempt }, account, role) =>
        sign((machines) =>
          machines.answerAwsSignIn({
            attempt,
            account,
            ...(role === undefined ? {} : { role }),
          }),
        ),
      cancel: ({ attempt }) => sign((machines) => machines.cancelAwsSignIn({ attempt })),
      open: options.openInBrowser,
    },
    profiles: () => answer((machines) => machines.listAwsSetupProfiles()),
    read: () => answer(async (machines) => (await machines.getAwsSetup()).setup),
    begin: (profile, region) =>
      press((machines) =>
        machines.beginAwsSetup({ profile, ...(region === undefined ? {} : { region }) }),
      ),
    template: (sizes) =>
      answer(
        async (machines) =>
          (await machines.getAwsSetupTemplate(sizes === undefined ? {} : { sizes }))
            .template,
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
