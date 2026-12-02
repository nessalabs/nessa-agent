---- MODULE OutsideAppKeys ----
\* A key the person makes in Settings for a program outside Nessa.
\*
\* The gateway owns each key: none, active, revoked. Issue is idempotent by
\* request id, and only the first answer to a request carries the secret.
\* Settings owns its dialog and stamps every issue with the dialog's version:
\* an answer for a dialog closed or opened again since is dropped, and its key
\* stays listed. The program that uses a key is OutsideAppLink.tla.
EXTENDS Naturals

CONSTANTS Keys, Reqs, MaxVersion

None == "none"

VARIABLES
  key,        \* the gateway's keys: none, active, revoked
  madeBy,     \* which request made which key (None until it is made)
  secretOut,  \* how many answers have carried each key's secret
  shown,      \* how many times Settings showed each key's secret
  dialog,     \* Settings' dialog: phase, version, request, key
  answers     \* issue answers on their way to Settings

vars == <<key, madeBy, secretOut, shown, dialog, answers>>

Phases == {"closed", "naming", "issuing", "showing"}

TypeOK ==
  /\ key \in [Keys -> {None, "active", "revoked"}]
  /\ madeBy \in [Reqs -> Keys \cup {None}]
  /\ secretOut \in [Keys -> Nat] /\ shown \in [Keys -> Nat]
  /\ dialog.phase \in Phases /\ dialog.version \in 0..MaxVersion
  /\ dialog.req \in Reqs \cup {None} /\ dialog.key \in Keys \cup {None}
  /\ answers \subseteq [version: 0..MaxVersion, key: Keys, secret: BOOLEAN]

Init ==
  /\ key = [k \in Keys |-> None]
  /\ madeBy = [r \in Reqs |-> None]
  /\ secretOut = [k \in Keys |-> 0] /\ shown = [k \in Keys |-> 0]
  /\ dialog = [phase |-> "closed", version |-> 0, req |-> None, key |-> None]
  /\ answers = {}

Gateway == <<key, madeBy, secretOut>>

Open ==
  /\ dialog.phase = "closed" /\ dialog.version < MaxVersion
  /\ dialog' = [phase |-> "naming", version |-> dialog.version + 1,
                req |-> None, key |-> None]
  /\ UNCHANGED <<key, madeBy, secretOut, shown, answers>>

\* Make: a fresh request id, kept for retries of this one issue.
Make(r) ==
  /\ dialog.phase = "naming" /\ madeBy[r] = None
  /\ dialog' = [dialog EXCEPT !.phase = "issuing", !.req = r]
  /\ UNCHANGED <<key, madeBy, secretOut, shown, answers>>

Close ==
  /\ dialog.phase # "closed" /\ dialog.version < MaxVersion
  /\ dialog' = [phase |-> "closed", version |-> dialog.version + 1,
                req |-> None, key |-> None]
  /\ UNCHANGED <<key, madeBy, secretOut, shown, answers>>

\* The issue (or a retry of it) reaches the gateway. A request seen before
\* answers the same key with no secret.
Issue ==
  /\ dialog.phase = "issuing"
  /\ LET r == dialog.req IN
     IF madeBy[r] = None
     THEN /\ \E free \in Keys : key[free] = None
          /\ LET k == CHOOSE free \in Keys : key[free] = None IN
             /\ key' = [key EXCEPT ![k] = "active"]
             /\ madeBy' = [madeBy EXCEPT ![r] = k]
             /\ secretOut' = [secretOut EXCEPT ![k] = @ + 1]
             /\ answers' = answers \cup
                  {[version |-> dialog.version, key |-> k, secret |-> TRUE]}
     ELSE /\ answers' = answers \cup
               {[version |-> dialog.version, key |-> madeBy[r], secret |-> FALSE]}
          /\ UNCHANGED <<key, madeBy, secretOut>>
  /\ UNCHANGED <<shown, dialog>>

Revoke(k) ==
  /\ key[k] = "active"
  /\ key' = [key EXCEPT ![k] = "revoked"]
  /\ UNCHANGED <<madeBy, secretOut, shown, dialog, answers>>

Answer(a) ==
  /\ answers' = answers \ {a}
  /\ IF dialog.phase = "issuing" /\ dialog.version = a.version
     THEN /\ dialog' = [dialog EXCEPT !.phase = "showing", !.key = a.key]
          /\ shown' = IF a.secret THEN [shown EXCEPT ![a.key] = @ + 1] ELSE shown
     ELSE UNCHANGED <<dialog, shown>>
  /\ UNCHANGED Gateway

Next ==
  \/ Open \/ Close \/ Issue \/ \E r \in Reqs : Make(r)
  \/ \E k \in Keys : Revoke(k)
  \/ \E a \in answers : Answer(a)

Spec == Init /\ [][Next]_vars

SecretLeavesOnce == \A k \in Keys : secretOut[k] <= 1
SecretShownOnce == \A k \in Keys : shown[k] <= 1
ShowingIsThisRequest ==
  dialog.phase = "showing" => madeBy[dialog.req] = dialog.key
====
