import { AwsSignInCause, AwsSignInStep, type AwsRegion } from "@nessa/client/internal"
import { expect, it } from "vitest"
import {
  awsAccountsNamed,
  awsProfileDetail,
  awsRegionHere,
  awsSignInFailure,
  awsSignInMoving,
  awsSignInOpen,
} from "./aws-sign-in"

const regions: AwsRegion[] = [
  { id: "us-east-1", name: "N. Virginia" },
  { id: "us-west-2", name: "Oregon" },
  { id: "ca-central-1", name: "Canada" },
]

it("spec_awssign_002_reads a sign-in again only while AWS or the browser has the next move", () => {
  const steps = Object.values(AwsSignInStep)
  const those = (which: typeof awsSignInOpen) =>
    steps.filter((step) => which({ attempt: 1, step }))
  expect(those(awsSignInMoving)).toEqual(["opening", "waiting", "finishing"])
  expect(those(awsSignInOpen)).toEqual([
    "opening",
    "waiting",
    "finishing",
    "account",
    "role",
  ])
  expect(awsSignInOpen(undefined)).toBe(false)
})

it("says why each sign-in failed, and nothing about one the person left", () => {
  for (const cause of Object.values(AwsSignInCause)) {
    const said = awsSignInFailure({ attempt: 1, step: "failed", cause })
    if (cause === "cancelled") expect(said).toBeUndefined()
    else expect(said).toMatch(/\.$/)
  }
  const unknown = "constructor" as AwsSignInCause
  expect(awsSignInFailure({ attempt: 1, step: "failed", cause: unknown })).toMatch(
    /did not sign you in/,
  )
  expect(awsSignInFailure({ attempt: 1, step: "waiting" })).toBeUndefined()
})

it("starts from the region nearest the computer's time zone that AWS setup offers", () => {
  expect(awsRegionHere("America/Vancouver", regions)).toBe("us-west-2")
  expect(awsRegionHere("America/Toronto", regions)).toBe("ca-central-1")
  expect(awsRegionHere("America/New_York", regions)).toBe("us-east-1")
  expect(awsRegionHere("Asia/Tokyo", regions)).toBe("us-east-1")
  expect(awsRegionHere("", regions)).toBe("us-east-1")
  expect(awsRegionHere("America/Vancouver", [])).toBeUndefined()
})

it("spec_awssign_001_says whose account a profile is, or how it gets its keys", () => {
  expect(
    awsProfileDetail(
      {
        name: "work",
        kind: "console",
        account: "000000000000",
        identity: "ada",
        region: "us-west-2",
      },
      regions,
    ),
  ).toBe("000000000000 · ada · Oregon")
  expect(awsProfileDetail({ name: "old", kind: "keys" }, regions)).toBe("Access keys")
  expect(
    awsProfileDetail({ name: "far", kind: "other", region: "mx-central-1" }, regions),
  ).toBe("Another way of signing in · mx-central-1")
  expect(awsProfileDetail({ name: "a", kind: "constructor" as never }, regions)).toBe(
    "Another way of signing in",
  )
})

it("finds an account by its name or its number", () => {
  const accounts = [
    { id: "000000000000", name: "Production" },
    { id: "000000000001", name: "Sandbox" },
  ]
  expect(awsAccountsNamed(accounts, " ")).toEqual(accounts)
  expect(awsAccountsNamed(accounts, "sand")).toEqual([accounts[1]])
  expect(awsAccountsNamed(accounts, "0001")).toEqual([accounts[1]])
  expect(awsAccountsNamed(accounts, "nobody")).toEqual([])
})
