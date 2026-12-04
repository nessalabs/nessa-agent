---------------- MODULE GuestEnroll ----------------
\* Finite safety abstraction of how a guest key comes to be on someone's own
\* gateway P, and what the org's relay serves. Kai's own gateway holds gK and
\* Eve's holds gE. The org's gateway O signs, for the person signed in to it,
\* an enrollment statement naming their own key and P; P admits a key only
\* with one, only while linked to the org, and only while a share might reach
\* that person. GuestReach.tla follows what an enrolled guest reaches.
\*
\* Authorities, each read where it is used and never copied:
\* - P's registry: the org link written by P's owner (`linked`), each guest
\*   credential (`cred`) and its link to the person O signed for (`link`),
\*   written once at enrollment;
\* - P's grant store: whether a share names Kai (`shareK`) or team T
\*   (`shareT`); nothing names Eve;
\* - the relay's live table (`serving`), admitting P only with the
\*   registration O signed for P's key while P is linked.

Keys == {"gK", "gE"}
Person(g) == IF g = "gK" THEN "kai" ELSE "eve"

VARIABLES linked, serving, shareK, shareT, cred, link, relayBad

vars == <<linked, serving, shareK, shareT, cred, link, relayBad>>

\* Whether some share on P might reach a person, as enrollment asks: Kai by
\* name, or T for anyone (O proves the team per statement later).
MightReach(p) == (p = "kai" /\ shareK) \/ shareT

\* A read P admits: the linked person's own share, or a team share for Kai,
\* who is in T (GuestReach.tla follows team changes).
Reads(g) == linked /\ cred[g] /\ link[g] = "kai" /\ (shareK \/ shareT)

TypeOK ==
  /\ linked \in BOOLEAN /\ serving \in BOOLEAN
  /\ shareK \in BOOLEAN /\ shareT \in BOOLEAN
  /\ cred \in [Keys -> BOOLEAN]
  /\ link \in [Keys -> {"none", "kai", "eve"}]
  /\ relayBad \in BOOLEAN

Init ==
  /\ linked = FALSE /\ serving = FALSE
  /\ shareK = FALSE /\ shareT = FALSE
  /\ cred = [g \in Keys |-> FALSE]
  /\ link = [g \in Keys |-> "none"]
  /\ relayBad = FALSE

\* P's owner links P to the org with a registration O signed for P's key.
Link ==
  /\ ~linked /\ linked' = TRUE
  /\ UNCHANGED <<serving, shareK, shareT, cred, link, relayBad>>

\* P's owner unlinks P: the relay drops it and every guest of the org goes.
Unlink ==
  /\ linked /\ linked' = FALSE /\ serving' = FALSE
  /\ cred' = [g \in Keys |-> FALSE] /\ link' = [g \in Keys |-> "none"]
  /\ UNCHANGED <<shareK, shareT, relayBad>>

\* P registers with the org's relay, presenting its registration.
Serve ==
  /\ ~serving /\ linked /\ serving' = TRUE
  /\ relayBad' = (relayBad \/ ~linked)
  /\ UNCHANGED <<linked, shareK, shareT, cred, link>>

\* The relay drops P (sleep, network).
Drop ==
  /\ serving /\ serving' = FALSE
  /\ UNCHANGED <<linked, shareK, shareT, cred, link, relayBad>>

SetShareK ==
  /\ shareK' = ~shareK
  /\ UNCHANGED <<linked, serving, shareT, cred, link, relayBad>>

SetShareT ==
  /\ shareT' = ~shareT
  /\ UNCHANGED <<linked, serving, shareK, cred, link, relayBad>>

\* A key's holder enrolls through the relay with the statement O signed for
\* their own person and key. P links the key to that person, once.
Enroll(g) ==
  /\ linked /\ serving /\ ~cred[g] /\ MightReach(Person(g))
  /\ cred' = [cred EXCEPT ![g] = TRUE]
  /\ link' = [link EXCEPT ![g] = Person(g)]
  /\ UNCHANGED <<linked, serving, shareK, shareT, relayBad>>

\* P's owner removes a guest key.
RemoveGuest(g) ==
  /\ cred[g]
  /\ cred' = [cred EXCEPT ![g] = FALSE]
  /\ link' = [link EXCEPT ![g] = "none"]
  /\ UNCHANGED <<linked, serving, shareK, shareT, relayBad>>

Next ==
  /\ ~relayBad
  /\ \/ Link \/ Unlink \/ Serve \/ Drop \/ SetShareK \/ SetShareT
     \/ \E g \in Keys : Enroll(g) \/ RemoveGuest(g)

Spec == Init /\ [][Next]_vars

\* The org relay serves P only while P is linked to the org.
RelayServesOnlyRegistered == ~relayBad /\ (serving => linked)

\* Every guest credential carries the link its enrollment wrote.
NoGuestWithoutLink == \A g \in Keys : cred[g] <=> link[g] # "none"

\* A key is linked to the person O signed for, never anyone else.
LinkMatchesStatement == \A g \in Keys : link[g] \in {"none", Person(g)}

\* Nothing on P names Eve, so her key reads nothing.
EveReachesNothing == ~Reads("gE")

\* A guest exists only on a linked gateway.
NoGuestUnlinked == (\E g \in Keys : cred[g]) => linked
====
