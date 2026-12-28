const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

export const probes = [
  {
    document: "gateway-account-introduced-phone",
    name: "Commit an audited introduction without deciding it again",
    expectedRules: ["OneOpenPerPhone"],
    mutate: (spec) => replaceOnce(spec, "\nRecheck == TRUE", "\nRecheck == FALSE"),
  },
  {
    document: "gateway-account-introduced-phone",
    name: "Answer an identical ask that lost the race unavailable",
    expectedRules: ["UnavailableOnlyWhenUnaudited"],
    mutate: (spec) =>
      replaceOnce(spec, "\nMatchAfterAudit == TRUE", "\nMatchAfterAudit == FALSE"),
  },
  {
    document: "gateway-introduced-phone-sign-out",
    name: "Record an introduction without looking whether the sign-in ended",
    expectedRules: ["NothingWaitsSignedOut"],
    mutate: (spec) =>
      replaceOnce(spec, "\nRereadCount == TRUE", "\nRereadCount == FALSE"),
  },
  {
    document: "gateway-introduced-phone-sign-out",
    name: "Count the ended sign-in after ending what waits",
    expectedRules: ["NothingWaitsSignedOut"],
    mutate: (spec) => replaceOnce(spec, "\nCountFirst == TRUE", "\nCountFirst == FALSE"),
  },
  {
    document: "gateway-introduced-phone-sign-out",
    name: "Read the count only after the phone was checked",
    expectedRules: ["NothingWaitsSignedOut"],
    mutate: (spec) => replaceOnce(spec, "\nReadFirst == TRUE", "\nReadFirst == FALSE"),
  },
  {
    document: "gateway-pairing-waiting",
    name: "Stop the stream when a policy store cannot answer",
    expectedRules: ["StopsOnlyWhenRefused"],
    mutate: (spec) =>
      replaceOnce(spec, "\nRetryPolicyErrors == TRUE", "\nRetryPolicyErrors == FALSE"),
  },
  {
    document: "gateway-pairing-waiting",
    name: "Retry every second however long the failure lasts",
    expectedRules: ["WaitGrows"],
    mutate: (spec) =>
      replaceOnce(spec, "\nGrowingWait == TRUE", "\nGrowingWait == FALSE"),
  },
]
