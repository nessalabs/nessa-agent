const door = "gateway-sign-in-door"

const without = (rule, name, expectedRules) => ({
  document: door,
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
  without("CompareTheNumber", "Compare who is signed in, not which sign-in", [
    "HeldSignInStays",
  ]),
  without("ShutTheDoorFirst", "Take the sign-in away with the door open", [
    "HeldSignInStays",
  ]),
  without("WaitForHolders", "Take the sign-in away while work holds its pass", [
    "HeldSignInStays",
  ]),
  without("DropAReadWhileItEnds", "Let a read open the door while somebody leaves", [
    "NoPassWhileItEnds",
  ]),
  without("DropAnOldRead", "Let a read from before the sign-out open the door after it", [
    "ThePassIsForWhoIsSignedIn",
  ]),
]
