const signIn = "gateway-cloud-sign-in"

const without = (rule, name, expectedRules) => ({
  document: signIn,
  name,
  expectedRules,
  mutate(spec) {
    const before = `${rule} == TRUE`
    if (spec.split(before).length !== 2)
      throw new Error(`The expected unique sign-in rule was not found: ${rule}`)
    return spec.replace(before, `${rule} == FALSE`)
  },
})

export const probes = [
  without("AskBeforeSaving", "Save a sign-in that was cancelled meanwhile", [
    "NothingWrong",
  ]),
  without("KeepTheOldOneToEnd", "Write a new sign-in over the old one", [
    "NoneIsForgotten",
  ]),
  without("KeepTheUnwantedOne", "Throw away a sign-in nobody wants any more", [
    "NoneIsForgotten",
  ]),
  without("CompareTheToken", "Sign out on news about an earlier sign-in", [
    "NothingWrong",
    "NoneIsForgotten",
  ]),
  without("ForgetOnlyWhatEnded", "Forget a sign-in before the service ended it", [
    "NoneIsForgotten",
  ]),
]
