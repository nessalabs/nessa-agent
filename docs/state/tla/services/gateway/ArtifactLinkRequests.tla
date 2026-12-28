---- MODULE ArtifactLinkRequests ----
\* A person links one artifact to one chat and takes that link away by hand,
\* several times over. The answer to a request can be lost, and the request is
\* then sent again, also after later ones were carried out. The store keeps each
\* request with its answer in the transaction that carries it out.
EXTENDS Naturals, Sequences, TLC

Requests == 1..4

VARIABLES asked, linked, change, kept, told, last
vars == <<asked, linked, change, kept, told, last>>

\* asked[r]: what request r asks for, or no when it was not sent yet. linked:
\* the chat has the artifact. change: the artifact's change number. kept[r]:
\* the change number request r was answered with, or 0. told[r]: the numbers it
\* was ever answered with. last: what the latest request that was carried out for
\* the first time asked for.

Init ==
  /\ asked = [r \in Requests |-> "no"] /\ linked = FALSE /\ change = 1
  /\ kept = [r \in Requests |-> 0] /\ told = [r \in Requests |-> {}]
  /\ last = "unlink"

\* Controls replace this.
Known(r) == kept[r] # 0

Ask(r, what) ==
  /\ asked[r] = "no" /\ (r > 1 => asked[r - 1] # "no")
  /\ asked' = [asked EXCEPT ![r] = what]
  /\ UNCHANGED <<linked, change, kept, told, last>>

\* The store takes a request, for the first time or again. Linking a chat that
\* has the artifact, or unlinking one that has not, moves no number.
Take(r) ==
  /\ asked[r] # "no"
  /\ IF Known(r)
     THEN /\ told' = [told EXCEPT ![r] = @ \cup {kept[r]}]
          /\ UNCHANGED <<asked, linked, change, kept, last>>
     ELSE LET want == asked[r] = "link"
              next == IF linked = want THEN change ELSE change + 1
          IN /\ change < 6
             /\ linked' = want /\ change' = next
             /\ kept' = [kept EXCEPT ![r] = next]
             /\ told' = [told EXCEPT ![r] = @ \cup {next}]
             /\ last' = IF kept[r] = 0 THEN asked[r] ELSE last
             /\ UNCHANGED asked

Next == \E r \in Requests : Take(r) \/ (\E what \in {"link", "unlink"} : Ask(r, what))

Spec == Init /\ [][Next]_vars

\* The link is as the latest request left it. No request sent again undoes it.
LatestStands == linked = (last = "link")

\* A request is given the same answer however often it is sent.
OneAnswer == \A r \in Requests : \A a, b \in told[r] : a = b
====
