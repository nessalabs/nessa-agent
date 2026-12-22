const keeping = "gateway-account-key-keeping"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique account key text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const without = (rule, name, expectedRules) => ({
  document: keeping,
  name,
  expectedRules,
  mutate: (spec) => replaceOnce(spec, `${rule} == TRUE`, `${rule} == FALSE`),
})

const reaches = (witness, name) => ({
  document: keeping,
  name,
  expectedRules: ["UnmarkedMeansStored"],
  mutate: (spec) =>
    replaceOnce(spec, "UnmarkedMeansStored ==", `UnmarkedMeansStored == ${witness} /\\`),
})

export const probes = [
  without("SaveBeforeSending", "Send a new key before saving its secret", [
    "SomebodyCanGoOn",
  ]),
  without("NameTheRevision", "Store a change decided on an older record", [
    "OneFirstKey",
    "ShutOutStaysOut",
    "SomebodyCanGoOn",
  ]),
  without("NeverGoBack", "Accept an older record", ["NeverDecidesOnOlder", "SomebodyCanGoOn"]),
  without("ClearOnlyWhenStored", "Clear the vault's mark when the change is sent", [
    "UnmarkedMeansStored",
  ]),
  without("KeepNewCodeOverStored", "Take the stored code over one just made here", [
    "NewCodeIsKept",
  ]),
  without("RemovalMakesANewKey", "Shut a device out without a new key", [
    "ShutOutStaysOut",
  ]),
  reaches("NeverRemoved", "A device can be shut out"),
  reaches("NeverSettled", "Both devices end with the second code"),
]
