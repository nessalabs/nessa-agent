/** How a profile gets its keys. */
export type AwsProfileKind =
  "console" | "keys" | "singleSignOn" | "assumedRole" | "process" | "other"

/** One AWS profile found on this computer. */
export interface AwsProfile {
  readonly name: string
  readonly region?: string
  readonly kind: AwsProfileKind
  readonly account?: string
  readonly identity?: string
}

export interface AwsRegion {
  readonly id: string
  readonly name: string
}

export interface AwsSignInAccount {
  readonly id: string
  readonly name: string
}

/** Where a browser sign-in stands. */
export type AwsSignInStep =
  "opening" | "waiting" | "finishing" | "account" | "role" | "done" | "failed"

/** Why a sign-in ended without a profile. */
export type AwsSignInCause =
  | "cancelled"
  | "expired"
  | "notAllowed"
  | "refused"
  | "unreachable"
  | "unknownAddress"
  | "noAccess"
  | "notSaved"

/** Signing in to AWS with the browser, as far as the page reads it. */
export interface AwsSignInView {
  readonly attempt: number
  readonly step: AwsSignInStep
  readonly url?: string
  readonly accounts?: readonly AwsSignInAccount[]
  readonly truncated?: boolean
  readonly account?: AwsSignInAccount
  readonly roles?: readonly string[]
  readonly profile?: string
  readonly cause?: AwsSignInCause
}

const settled: ReadonlySet<AwsSignInView["step"]> = new Set(["done", "failed"])
const answered: ReadonlySet<AwsSignInView["step"]> = new Set(["account", "role"])

export const awsSignInOpen = (view: AwsSignInView | undefined): boolean =>
  view !== undefined && !settled.has(view.step)

export const awsSignInMoving = (view: AwsSignInView | undefined): boolean =>
  view !== undefined && awsSignInOpen(view) && !answered.has(view.step)

const failures: Readonly<Record<AwsSignInCause, string | undefined>> = {
  cancelled: undefined,
  expired: "The sign-in ran out of time. Try again.",
  notAllowed:
    "This AWS user may not sign in from an app. Ask an admin to add the policy SignInLocalDevelopmentAccess, then try again.",
  refused: "AWS did not sign you in. Try again.",
  unreachable: "Nessa could not reach AWS. Check the connection and try again.",
  unknownAddress: "AWS knows no company at that address. Check it and try again.",
  noAccess:
    "This sign-in has no access to an AWS account here. Ask your AWS admin for it.",
  notSaved:
    "You signed in, but Nessa could not save it on this computer. Check the disk.",
}

export function awsSignInFailure(view: AwsSignInView | undefined): string | undefined {
  if (view?.step !== "failed") return undefined
  const cause = view.cause
  if (cause !== undefined && Object.hasOwn(failures, cause)) return failures[cause]
  return failures.refused
}

const zones: readonly (readonly [RegExp, string])[] = [
  [/^America\/(Toronto|Montreal|Halifax|St_Johns|Moncton)$/, "ca-central-1"],
  [/^America\/(Edmonton|Winnipeg|Regina)$/, "ca-west-1"],
  [
    /^(America\/(Los_Angeles|Vancouver|Tijuana|Phoenix|Denver|Boise|Anchorage|Whitehorse)|Pacific\/Honolulu|US\/Pacific)$/,
    "us-west-2",
  ],
  [
    /^America\/(Sao_Paulo|Bahia|Fortaleza|Recife|Argentina\/.+|Montevideo|Santiago)$/,
    "sa-east-1",
  ],
  [/^America\//, "us-east-1"],
  [/^Europe\/(London|Jersey|Guernsey|Isle_of_Man)$/, "eu-west-2"],
  [/^(Europe\/(Dublin|Lisbon)|Atlantic\/.+)$/, "eu-west-1"],
  [/^Europe\/(Stockholm|Oslo|Helsinki|Copenhagen|Tallinn|Riga|Vilnius)$/, "eu-north-1"],
  [/^Europe\/(Paris|Brussels|Monaco|Luxembourg|Madrid)$/, "eu-west-3"],
  [/^(Europe|Africa)\//, "eu-central-1"],
  [/^Asia\/(Kolkata|Calcutta|Colombo|Dhaka|Karachi|Kathmandu)$/, "ap-south-1"],
  [/^Asia\/Tokyo$/, "ap-northeast-1"],
  [/^Asia\/Seoul$/, "ap-northeast-2"],
  [/^Australia\/|^Pacific\/Auckland$/, "ap-southeast-2"],
  [/^Asia\//, "ap-southeast-1"],
]

export function awsRegionHere(
  timeZone: string,
  regions: readonly AwsRegion[],
): string | undefined {
  const near = zones.find(([zone]) => zone.test(timeZone))?.[1]
  return (regions.find((region) => region.id === near) ?? regions[0])?.id
}

export const awsRegionName = (id: string, regions: readonly AwsRegion[]): string =>
  regions.find((region) => region.id === id)?.name ?? id

const kindWords: Readonly<Record<AwsProfile["kind"], string>> = {
  console: "Signed in with the browser",
  keys: "Access keys",
  singleSignOn: "Company sign-in",
  assumedRole: "Assumes a role",
  process: "Keys from a command",
  other: "Another way of signing in",
}

export function awsProfileDetail(
  profile: AwsProfile,
  regions: readonly AwsRegion[],
): string {
  const kind = Object.hasOwn(kindWords, profile.kind)
    ? kindWords[profile.kind]
    : kindWords.other
  const who =
    profile.account === undefined
      ? [kind]
      : [profile.account, ...(profile.identity === undefined ? [] : [profile.identity])]
  const where =
    profile.region === undefined ? [] : [awsRegionName(profile.region, regions)]
  return [...who, ...where].join(" · ")
}

export function awsAccountsNamed(
  accounts: readonly AwsSignInAccount[],
  typed: string,
): readonly AwsSignInAccount[] {
  const wanted = typed.trim().toLowerCase()
  if (wanted === "") return accounts
  return accounts.filter(
    ({ id, name }) => name.toLowerCase().includes(wanted) || id.includes(wanted),
  )
}
