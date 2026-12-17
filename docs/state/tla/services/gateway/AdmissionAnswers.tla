---- MODULE AdmissionAnswers ----
\* What one session hears when its admission fails, on the two surfaces that
\* read the same session: a window's request and a subscription (such as
\* `pairing.waiting`).
\*
\* Owners, one fact each:
\*  - the session store and Cedar own whether the session is good; when they
\*    cannot answer now they say so (`AccessError::Unavailable`), and a store
\*    that holds an older revision than the session was checked at says
\*    `StaleRevision`;
\*  - `AccessError::refusal` owns which errors stand and which pass: it is
\*    the one classifier, and every admission reads it;
\*  - each surface owns only what it does with the code it is answered:
\*    `temporarily_unavailable` waits and asks again, `unauthorized` signs the
\*    window out or ends the subscription.
EXTENDS Naturals

VARIABLES authority, cred, view, seen
vars == <<authority, cred, view, seen>>

Surfaces == {"request", "subscription"}
\* "up" answers; "down" cannot answer now; "stale" holds an older revision.
Authorities == {"up", "down", "stale"}
Errors == {"none", "Unavailable", "StaleRevision", "CredentialRevoked"}
Views == {"live", "waiting", "signedOut"}

\* Implementation switches. Each negative control turns one off.
MomentaryAnswersWait == TRUE \* a store that cannot answer is temporarily_unavailable
OneClassifier == TRUE        \* every admission asks the same classifier

\* The error admission meets now. The store is asked first, so a store that
\* cannot answer hides whether the credential is still good.
ErrorNow ==
    IF authority = "down" THEN "Unavailable"
    ELSE IF authority = "stale" THEN "StaleRevision"
    ELSE IF cred = "revoked" THEN "CredentialRevoked"
    ELSE "none"

\* The one classifier: an error passes when the authority could not answer now.
Momentary(e) == e \in {"Unavailable", "StaleRevision"}
\* A second copy on one surface that disagrees, as the Nessa Cloud webhook
\* turn admitter, external events and the browser login page did.
SecondCopy(e) == e = "Unavailable"
MomentaryFor(s, e) ==
    IF OneClassifier \/ s = "request" THEN Momentary(e) ELSE SecondCopy(e)

Code(s, e) ==
    IF e = "none" THEN "ok"
    ELSE IF MomentaryAnswersWait /\ MomentaryFor(s, e) THEN "temporarily_unavailable"
    ELSE "unauthorized"

Init ==
    /\ authority = "up"
    /\ cred = "valid"
    /\ view = [s \in Surfaces |-> "live"]
    /\ seen = [s \in Surfaces |-> "none"]

StoreFails ==
    /\ authority = "up"
    /\ \E a \in {"down", "stale"} : authority' = a
    /\ UNCHANGED <<cred, view, seen>>

StoreRecovers ==
    /\ authority # "up"
    /\ authority' = "up"
    /\ UNCHANGED <<cred, view, seen>>

Revoke ==
    /\ cred = "valid"
    /\ cred' = "revoked"
    /\ UNCHANGED <<authority, view, seen>>

\* A surface that is not signed out asks; its view follows the code.
Ask(s) ==
    /\ view[s] # "signedOut"
    /\ LET e == ErrorNow
           c == Code(s, e)
       IN /\ seen' = [seen EXCEPT ![s] = e]
          /\ view' = [view EXCEPT ![s] =
                 IF c = "ok" THEN "live"
                 ELSE IF c = "temporarily_unavailable" THEN "waiting"
                 ELSE "signedOut"]
    /\ UNCHANGED <<authority, cred>>

Next == StoreFails \/ StoreRecovers \/ Revoke \/ \E s \in Surfaces : Ask(s)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ authority \in Authorities
    /\ cred \in {"valid", "revoked"}
    /\ view \in [Surfaces -> Views]
    /\ seen \in [Surfaces -> Errors]

\* A surface signs out only for a credential that really was refused.
NoFalseSignOut ==
    \A s \in Surfaces : view[s] = "signedOut" => cred = "revoked"

\* Two surfaces that met the same error did the same thing with it.
SurfacesAgree ==
    \A s, t \in Surfaces :
        (seen[s] = seen[t] /\ seen[s] # "none") => view[s] = view[t]

\* A surface waits only while it last met an authority that could not answer.
WaitsOnlyForTheStore ==
    \A s \in Surfaces : view[s] = "waiting" => Momentary(seen[s])
====
