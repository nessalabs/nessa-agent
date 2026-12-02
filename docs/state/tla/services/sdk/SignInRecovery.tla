---------------- MODULE SignInRecovery ----------------
EXTENDS Naturals
\* One person's message on one agent whose login may have expired. Each
\* attempt ends in a provider error frame. The adapter classifies the frame by
\* its profile's wire (the code, then that harness's structured field, never
\* text). Work still owed is resumed up to MaxResumes times; a sign-in failure
\* is final. The sign-in card shows for the latest input refused for sign-in
\* until the person sends again (Try again or a new message). Signing in is an
\* external flow and changes nothing here.
CONSTANT MaxResumes
VARIABLES wire, attempts, phase, frame, class, authShown, sent, signedIn, retired
vars == <<wire, attempts, phase, frame, class, authShown, sent, signedIn, retired>>
Wires == {"claude", "codex", "none"}
Fields == {"claudeAuth", "codexUnauthorized", "codexUnauthorizedRetrying", "other", "none"}
\* "authRequired" is ACP's -32000, "internal" is JSON-RPC's -32603.
Frames == [code : {"authRequired", "internal"}, field : Fields]
NoFrame == [code |-> "none", field |-> "none"]
\* Ground truth: what the pinned harness means by the frame.
SignInFrame(w, f) ==
  \/ f.code = "authRequired"
  \/ (w = "claude" /\ f.code = "internal" /\ f.field = "claudeAuth")
  \/ (w = "codex" /\ f.code = "internal" /\ f.field = "codexUnauthorized")
\* The adapter's decision (authentication.rs, then leaves_work_owed).
Classify(w, f) ==
  IF f.code = "authRequired" THEN "auth"
  ELSE IF w = "claude" /\ f.code = "internal" /\ f.field = "claudeAuth" THEN "auth"
  ELSE IF w = "codex" /\ f.code = "internal" /\ f.field = "codexUnauthorized" THEN "auth"
  ELSE "owed"
\* `retired` is the window's recovery check seeing a newer input.
Card == phase = "failed" /\ class = "auth" /\ ~retired
Init ==
  /\ wire \in Wires /\ attempts = 1 /\ phase = "running" /\ frame = NoFrame
  /\ class = "none" /\ authShown = 0 /\ sent = FALSE /\ signedIn = FALSE /\ retired = FALSE
Fail(f) ==
  /\ phase = "running"
  /\ frame' = f /\ class' = Classify(wire, f) /\ phase' = "failed"
  /\ authShown' = IF SignInFrame(wire, f) THEN authShown + 1 ELSE authShown
  /\ UNCHANGED <<wire, attempts, sent, signedIn, retired>>
Resume ==
  /\ phase = "failed" /\ class = "owed" /\ attempts <= MaxResumes /\ ~sent
  /\ attempts' = attempts + 1 /\ phase' = "running"
  /\ UNCHANGED <<wire, frame, class, authShown, sent, signedIn, retired>>
SignIn ==
  /\ Card /\ ~signedIn
  /\ signedIn' = TRUE
  /\ UNCHANGED <<wire, attempts, phase, frame, class, authShown, sent, retired>>
SendAgain ==
  /\ phase = "failed" /\ ~sent
  /\ sent' = TRUE /\ retired' = TRUE
  /\ UNCHANGED <<wire, attempts, phase, frame, class, authShown, signedIn>>
Next == (\E f \in Frames : Fail(f)) \/ Resume \/ SignIn \/ SendAgain
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ wire \in Wires /\ attempts \in 1..(MaxResumes + 1)
  /\ phase \in {"running", "failed"} /\ frame \in Frames \cup {NoFrame}
  /\ class \in {"none", "auth", "owed"} /\ authShown \in 0..(MaxResumes + 1)
  /\ sent \in BOOLEAN /\ signedIn \in BOOLEAN /\ retired \in BOOLEAN
\* The class the adapter chose is what the harness meant.
ClassIsTruth == phase = "failed" => ((class = "auth") <=> SignInFrame(wire, frame))
\* A sign-in failure is never run again, so the person sees it once.
SignInShownOnce == authShown <= 1
SignInIsFinal == (phase = "running" /\ attempts > 1) => authShown = 0
\* The card is for a sign-in refusal only, and a later message retires it.
CardOnlyForSignIn == Card => SignInFrame(wire, frame)
CardRetiredBySend == sent => ~Card
\* Signing in never retires the card by itself.
SignInKeepsCard == (signedIn /\ ~sent /\ phase = "failed" /\ class = "auth") => Card
ResumesBounded == attempts <= MaxResumes + 1
=============================================================================
