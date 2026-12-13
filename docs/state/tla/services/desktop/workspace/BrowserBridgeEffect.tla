---- MODULE BrowserBridgeEffect ----
\* Desktop side of the agent browser bridge: carrying out a granted request
\* on the live page and reporting what happened.
\*
\* Owners:
\*   - the native host owns the page's document token `doc`, set from the
\*     web view's navigation-commit callback (new document, reload, re-open
\*     after parking); pushState does not change it;
\*   - the desktop owns whether the tab's view is live; a parked or closed
\*     tab refuses before anything is sent (not modeled here);
\*   - the gateway owns which request it is waiting on (`cur`) and each
\*     request's outcome as told to the agent.
\* The check and the effect run in one task inside the page, in an isolated
\* script world: the script compares the page's token with the approved
\* one and acts only if they match, so no navigation can come between them.
\* Answers carry their request id. A lost answer is "unconfirmed", never
\* "refused": the click may have landed.
EXTENDS Naturals, FiniteSets

Ids == {1, 2}
MaxDoc == 1

VARIABLES doc, cur, approved, sent, ans, out, effects, ran, lateRun
vars == <<doc, cur, approved, sent, ans, out, effects, ran, lateRun>>

Outcomes == {"none", "pending", "ok", "refused", "unconfirmed"}

TypeOK ==
  /\ doc \in 0..MaxDoc
  /\ cur \in 0..2
  /\ approved \in [Ids -> 0..MaxDoc]
  /\ sent \subseteq Ids
  /\ ans \subseteq [id : Ids, ok : BOOLEAN]
  /\ out \in [Ids -> Outcomes]
  /\ effects \subseteq (Ids \X (0..MaxDoc))
  /\ ran \subseteq Ids
  /\ lateRun \in BOOLEAN

Init ==
  /\ doc = 0 /\ cur = 0
  /\ approved = [i \in Ids |-> 0] /\ sent = {} /\ ans = {}
  /\ out = [i \in Ids |-> "none"] /\ effects = {} /\ ran = {} /\ lateRun = FALSE

Settled(i) == IF i = 0 THEN TRUE ELSE out[i] \in {"ok", "refused", "unconfirmed"}

\* A new request, approved for the document the person saw on the card.
Ask(i) ==
  /\ i = cur + 1 /\ Settled(cur)
  /\ cur' = i /\ approved' = [approved EXCEPT ![i] = doc]
  /\ out' = [out EXCEPT ![i] = "pending"]
  /\ UNCHANGED <<doc, sent, ans, effects, ran, lateRun>>

Send(i) ==
  /\ i = cur /\ out[i] = "pending" /\ i \notin sent
  /\ sent' = sent \cup {i}
  /\ UNCHANGED <<doc, cur, approved, ans, out, effects, ran, lateRun>>

\* The page script: check and effect in one step. An action may navigate.
\* The host runs each request id at most once and answers a repeat from its
\* record (a resend after a lost answer must not run again, or be refused).
\* Each command carries a deadline the host enforces. The gateway gives up
\* (Timeout) only after that deadline plus a margin, so once a request is
\* "unconfirmed" the host no longer runs it (timing assumption, not modeled
\* clocks).
Expired(i) == out[i] = "unconfirmed"

Run(i) ==
  /\ i \in sent
  /\ sent' = sent \ {i}
  /\ IF i \in ran
     THEN /\ ans' = ans \cup {[id |-> i, ok |-> \E d \in 0..MaxDoc : <<i, d>> \in effects]}
          /\ UNCHANGED <<doc, effects, ran, lateRun>>
     ELSE /\ ran' = ran \cup {i}
          /\ IF doc = approved[i] /\ ~Expired(i)
             THEN /\ effects' = effects \cup {<<i, doc>>}
                  /\ lateRun' = (lateRun \/ out[i] = "unconfirmed")
                  /\ ans' = ans \cup {[id |-> i, ok |-> TRUE]}
                  /\ doc' \in {doc, IF doc < MaxDoc THEN doc + 1 ELSE doc}
             ELSE /\ ans' = ans \cup {[id |-> i, ok |-> FALSE]}
                  /\ UNCHANGED <<doc, effects, lateRun>>
  /\ UNCHANGED <<cur, approved, out>>

\* The gateway takes only the answer to the request it is waiting on.
Deliver(r) ==
  /\ r \in ans /\ r.id = cur /\ out[r.id] = "pending"
  /\ out' = [out EXCEPT ![cur] = IF r.ok THEN "ok" ELSE "refused"]
  /\ ans' = ans \ {r}
  /\ UNCHANGED <<doc, cur, approved, sent, effects, ran, lateRun>>

\* No answer in time (window gone, connection lost, slow page).
Timeout ==
  /\ cur # 0 /\ (IF cur = 0 THEN FALSE ELSE out[cur] = "pending")
  /\ out' = [out EXCEPT ![cur] = "unconfirmed"]
  /\ UNCHANGED <<doc, cur, approved, sent, ans, effects, ran, lateRun>>

PersonNavigates ==
  /\ doc < MaxDoc
  /\ doc' = doc + 1
  /\ UNCHANGED <<cur, approved, sent, ans, out, effects, ran, lateRun>>




\* The desktop connection drops and comes back: answers in flight and
\* commands not yet run are lost.
Drop ==
  /\ (sent # {} \/ ans # {})
  /\ ans' = {} /\ sent' = {}
  /\ UNCHANGED <<doc, cur, approved, out, effects, ran, lateRun>>


Next ==
  \/ \E i \in Ids : Ask(i) \/ Send(i) \/ Run(i)
  \/ \E r \in ans : Deliver(r)
  \/ Timeout \/ PersonNavigates \/ Drop

Spec == Init /\ [][Next]_vars

\* Every effect landed on the exact document its request was approved for.
EffectOnApprovedDoc == \A e \in effects : e[2] = approved[e[1]]
\* A request whose effect landed is never reported to the agent as refused.
NoFalseRefusal == \A i \in Ids : (\E d \in 0..MaxDoc : <<i, d>> \in effects) => out[i] # "refused"
\* Nothing runs after the agent was told "unconfirmed" (a retry would act
\* twice).
NoRunAfterGiveUp == ~lateRun
\* "ok" is only ever told for a request whose own effect landed.
OkIsItsOwn == \A i \in Ids : out[i] = "ok" => \E d \in 0..MaxDoc : <<i, d>> \in effects
====
