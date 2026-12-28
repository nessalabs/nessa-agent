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
  without("OneCodeAtATime", "Spend two codes at once", ["NoneIsForgotten"]),
  without("AskBeforeUsing", "Use a sign-in that was cancelled meanwhile", [
    "NothingWrong",
  ]),
  without("KeepTheOldOneToEnd", "Write a new sign-in over the old one", [
    "NoneIsForgotten",
  ]),
  without("WriteDownFirst", "Keep a new sign-in in memory until it is used", [
    "NoneIsForgotten",
  ]),
  without("TakeTheSamePlace", "Treat the same person's new sign-in as somebody else's", [
    "UsedIsAlive",
  ]),
  without("CompareTheToken", "Sign out on news about an earlier sign-in", [
    "NothingWrong",
  ]),
  without("HearAfterTheAnswer", "Believe a refusal while a code is being spent", [
    "NothingWrong",
  ]),
  without("ForgetOnlyWhatEnded", "Forget a sign-in before the service ended it", [
    "NoneIsForgotten",
  ]),
  without("SpareWhatIsDecidedOn", "End a sign-in its attempt still decides on", [
    "NothingWrong",
  ]),
]
