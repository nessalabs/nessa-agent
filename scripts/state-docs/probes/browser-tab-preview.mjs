// Finite safety weakenings for the browser tab card and speaker.
// The harness resolves each document through the catalog and never edits its model.
const document = "desktop-workspace-browser-tab-preview"

export const probes = [
  {
    document,
    name: "Keep a picture from a reply to an older request",
    expectedRules: ["LatestPicture"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ IF open /\\ f.ask = asked /\\ f.seen = seen /\\ f.addr = known`,
        `  /\\ IF open /\\ f.seen = seen /\\ f.addr = known`,
      ),
  },
  {
    document,
    name: "Keep a picture from an earlier visit to the same address (A, B, A)",
    expectedRules: ["PictureIsThePage"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ IF open /\\ f.ask = asked /\\ f.seen = seen /\\ f.addr = known`,
        `  /\\ IF open /\\ f.ask = asked /\\ f.addr = known`,
      ),
  },
  {
    document,
    name: "Keep the old page's picture when a read reports a new address",
    expectedRules: ["PictureIsThePage"],
    mutate: (spec) =>
      spec.replace(
        `       THEN /\\ seen' = moves /\\ shot' = None /\\ shotAsk' = 0`,
        `       THEN /\\ seen' = moves /\\ UNCHANGED <<shot, shotAsk>>`,
      ),
  },
  {
    document,
    name: "Leave the card open when its tab comes to the front",
    expectedRules: ["CardBehindFront"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ front' = "a" /\\ card' = "idle"`,
        `  /\\ front' = "a" /\\ UNCHANGED card`,
      ),
  },
  {
    document,
    name: "Keep the speaker on a closed tab",
    expectedRules: ["ClosedForgotten"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ audible' = FALSE /\\ shot' = None /\\ shotAsk' = 0`,
        `  /\\ shot' = None /\\ shotAsk' = 0 /\\ UNCHANGED audible`,
      ),
  },
  {
    document,
    name: "Keep a picture that lands after its tab closed",
    expectedRules: ["ClosedForgotten"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ IF open /\\ f.ask = asked /\\ f.seen = seen /\\ f.addr = known`,
        `  /\\ IF f.ask = asked /\\ f.seen = seen /\\ f.addr = known`,
      ),
  },
]
