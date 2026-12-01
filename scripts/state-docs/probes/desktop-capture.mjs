export const uncertainStop = {
  document: "desktop-capture-lease",
  name: "Uncertain cleanup fabricates the stop an exact acknowledgment relies on",
  expectedRules: ["ReceiptRequiresConfirmedStop", "CaptureFactsHaveSource"],
  before: "s' = [s EXCEPT !.uncertain = TRUE]",
  after: `s' = IF s.slot = Slot(Dictate, "Releasing") /\\ s.result = "Sealed" /\\ s.admitted = {Dictate} /\\ Dictate \\in s.live
           THEN [StopHandle(s, Dictate) EXCEPT !.uncertain = TRUE]
           ELSE [s EXCEPT !.uncertain = TRUE]`,
}
