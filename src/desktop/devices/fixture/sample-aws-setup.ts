import type { AwsSetupGateway } from "../adapters/aws-setup-gateway"

const never = () => new Promise<never>(() => {})

export const sampleAwsSetup: AwsSetupGateway = {
  pollMs: 60_000,
  signIn: {
    timeZone: "America/Vancouver",
    pollMs: 60_000,
    openingPollMs: 60_000,
    read: async () => ({ ok: true, value: undefined }),
    begin: never,
    renew: never,
    choose: never,
    cancel: never,
    open: () => {},
  },
  profiles: never,
  read: async () => ({ ok: true, value: undefined }),
  begin: never,
  template: never,
  plan: never,
  back: never,
  approve: never,
  remove: never,
  again: never,
  served: never,
  close: never,
}
