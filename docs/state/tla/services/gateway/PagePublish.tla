---- MODULE PagePublish ----
\* One artifact published from one gateway to Nessa pages, when answers get
\* lost, the gateway stops, the person asks again and somebody else changes
\* the page meanwhile.
\*
\* Requests: "a" and "b" both publish the artifact for the first time, under
\* two request ids. "u" publishes it again, decided on the revision the
\* person saw. A person repeats a request with its own id after no answer.
\*
\* The network keeps every call it was given and may deliver it late or
\* twice. The cloud follows contract/releases in nessa-pages: a page keeps
\* the id that made it, and a switch happens only on the revision it names.
\* It remembers a finished switch for a while only, so a repeat may be
\* answered as done or as "changed".
\*
\* A private file is locked again on every try, so each try has its own
\* release. Uploading is not modelled: nothing it does is visible.
\*
\* To stay small: "b" asks after "a" did, the two being alike; "u" asks once
\* the page was live; and others change the page only while some request is
\* open, since nothing else can notice.
EXTENDS Naturals, FiniteSets, TLC

Firsts == {"a", "b"}
Reqs == Firsts \cup {"u"}
None == "none"
MaxTries == 2
MaxElsewhere == 1

VARIABLES page, went, net, slot, rec, run, say, saw, tries, elsewhere, wrong
vars == <<page, went, net, slot, rec, run, say, saw, tries, elsewhere, wrong>>

\* page: the cloud's pages by the id that made them, [rev, ever (the releases
\*   that ever went live), gone (releases no longer listed)]. A release that
\*   is listed says whether it ever was live.
\* went[r]: how often a switch for r happened.
\* net: calls sent and never withdrawn.
\* slot: saved. The artifact's page: none, being made under an id, or known.
\* rec[r]: saved. The one switch r may ever send, or done.
\* run: in memory. The publish at work, [r, at, id]. Work for one artifact
\*   takes turns.
\* say[r]: what the person was last told.
\* saw[r]: the revision r was decided on.
\* wrong: a switch happened on a revision other than the one r was decided on.

Init ==
  /\ page = <<>> /\ went = [r \in Reqs |-> 0] /\ net = {}
  /\ slot = [is |-> None, id |-> None]
  /\ rec = [r \in Reqs |-> [is |-> None]]
  /\ run = [r |-> None, at |-> None]
  /\ say = [r \in Reqs |-> "idle"]
  /\ saw = [r \in Reqs |-> 0]
  /\ tries = [r \in Reqs |-> 0]
  /\ elsewhere = 0 /\ wrong = FALSE

Idle == [r |-> None, at |-> None]
Tell(r, what) == say' = [say EXCEPT ![r] = what] /\ run' = Idle
Exists(p) == p \in DOMAIN page

\* What a request does first, from what is saved.
Create(r) ==
  LET id == IF slot.is = "making" THEN slot.id ELSE r
  IN /\ slot' = [is |-> "making", id |-> id]
     /\ net' = net \cup {[do |-> "create", id |-> id]}
     /\ run' = [r |-> r, at |-> "creating"]

Ask(r) ==
  /\ run = Idle /\ say[r] \in {"idle", "unknown"}
  /\ r = "b" => say["a"] # "idle"
  /\ r = "u" => slot.is = "page" /\ page[slot.id].ever # {}
  /\ \/ /\ rec[r].is = "switch"
        /\ net' = net \cup {rec[r].call}
        /\ run' = [r |-> r, at |-> "sent again"]
        /\ UNCHANGED <<slot, say, saw>>
     \/ /\ rec[r].is = None /\ r \in Firsts /\ slot.is # "page"
        /\ Create(r) /\ UNCHANGED <<say, saw>>
     \/ /\ rec[r].is = None /\ slot.is = "page"
        /\ run' = [r |-> r, at |-> "ready"]
        /\ saw' = IF r = "u" /\ say[r] = "idle"
                  THEN [saw EXCEPT ![r] = page[slot.id].rev] ELSE saw
        /\ UNCHANGED <<slot, net, say>>
  /\ UNCHANGED <<page, went, rec, tries, elsewhere, wrong>>

Made ==
  /\ run.at = "creating" /\ Exists(slot.id)
  /\ slot' = [slot EXCEPT !.is = "page"]
  /\ run' = [run EXCEPT !.at = "ready"]
  /\ UNCHANGED <<page, went, net, rec, say, saw, tries, elsewhere, wrong>>

\* The cloud says no before it looks at the id: a limit, or a sign-in that
\* ended. An earlier copy of the call may still have made the page, so its id
\* stays saved.
Gate ==
  /\ run.at = "creating" /\ Tell(run.r, "refused")
  /\ UNCHANGED <<page, went, net, slot, rec, saw, tries, elsewhere, wrong>>

\* The files are there. The switch is decided on the page as it is now, and
\* saved before it is sent.
Decide ==
  /\ run.at = "ready"
  /\ LET r == run.r
         p == page[slot.id]
         rev == IF r = "u" THEN saw[r] ELSE p.rev
         call == [do |-> "switch", id |-> r, page |-> slot.id, rev |-> rev,
                  rel |-> <<r, tries[r] + 1>>]
     IN IF (r \in Firsts /\ p.ever # {}) \/ (r = "u" /\ p.rev # saw[r])
        THEN /\ Tell(r, "refused")
             /\ UNCHANGED <<rec, net, saw, tries>>
        ELSE /\ tries[r] < MaxTries
             /\ tries' = [tries EXCEPT ![r] = @ + 1]
             /\ saw' = [saw EXCEPT ![r] = IF went[r] = 0 /\ @ = 0 THEN rev ELSE @]
             /\ rec' = [rec EXCEPT ![r] = [is |-> "switch", call |-> call]]
             /\ net' = net \cup {call}
             /\ run' = [run EXCEPT !.at = "switching"]
             /\ UNCHANGED say
  /\ UNCHANGED <<page, went, slot, elsewhere, wrong>>

\* The cloud takes a call, now, late or again.
TakeCreate(m) ==
  /\ m.do = "create" /\ ~Exists(m.id)
  /\ page' = (m.id :> [rev |-> 1, ever |-> {}, gone |-> {}]) @@ page
  /\ UNCHANGED <<went, net, slot, rec, run, say, saw, tries, elsewhere, wrong>>

TakeSwitch(m) ==
  /\ m.do = "switch"
  /\ page[m.page].rev = m.rev
  /\ page' = [page EXCEPT ![m.page] =
       [@ EXCEPT !.rev = @ + 1, !.ever = @ \cup {m.rel}]]
  /\ went' = [went EXCEPT ![m.id] = @ + 1]
  /\ wrong' = (wrong \/ m.rev # saw[m.id])
  /\ UNCHANGED <<net, slot, rec, run, say, saw, tries, elsewhere>>

\* An answer that arrives.
Call == rec[run.r].call
Waiting == run.at \in {"switching", "sent again"}
Switched ==
  /\ Waiting /\ Call.rel \in page[Call.page].ever
  /\ rec' = [rec EXCEPT ![run.r] = [is |-> "done"]]
  /\ Tell(run.r, "published")
  /\ UNCHANGED <<page, went, net, slot, saw, tries, elsewhere, wrong>>

\* "changed" says only that the page moved. This switch may be what moved
\* it, unless it was sent for the first time just now: the cloud answers a
\* copy of a call it just did as done. So a repeat reads the page's versions,
\* and a version that is no longer listed settles nothing.
Moved ==
  /\ Waiting
  /\ page[Call.page].rev # Call.rev
  /\ IF run.at = "switching"
     THEN /\ went[run.r] = 0
          /\ rec' = [rec EXCEPT ![run.r] = [is |-> "done"]]
          /\ Tell(run.r, "refused")
     ELSE IF Call.rel \in page[Call.page].gone
     THEN Tell(run.r, "unknown") /\ UNCHANGED rec
     ELSE IF Call.rel \in page[Call.page].ever
     THEN /\ rec' = [rec EXCEPT ![run.r] = [is |-> "done"]]
          /\ Tell(run.r, "published")
     ELSE /\ rec' = [rec EXCEPT ![run.r] = [is |-> "done"]]
          /\ Tell(run.r, "refused")
  /\ UNCHANGED <<page, went, net, slot, saw, tries, elsewhere, wrong>>

\* No answer in time, or the gateway stopped. Only what is saved is left.
Lost ==
  /\ run # Idle /\ Tell(run.r, "unknown")
  /\ UNCHANGED <<page, went, net, slot, rec, saw, tries, elsewhere, wrong>>

\* Another computer publishes, goes back or takes down, or moves the page
\* between public and private, which removes every release it had.
Elsewhere(p) ==
  /\ elsewhere < MaxElsewhere /\ page[p].ever # {}
  /\ run # Idle \/ \E r \in Reqs : say[r] = "unknown"
  /\ elsewhere' = elsewhere + 1
  /\ \E left \in BOOLEAN :
       page' = [page EXCEPT ![p] = [@ EXCEPT !.rev = @ + 1,
         !.gone = IF left THEN @
                  ELSE {rel \in Reqs \X (1..MaxTries) : rel[2] <= tries[rel[1]]}]]
  /\ UNCHANGED <<went, net, slot, rec, run, say, saw, tries, wrong>>

Next ==
  \/ \E r \in Reqs : Ask(r)
  \/ Made \/ Gate \/ Decide \/ Switched \/ Moved \/ Lost
  \/ \E m \in net : TakeCreate(m) \/ TakeSwitch(m)
  \/ \E p \in DOMAIN page : Elsewhere(p)

Spec == Init /\ [][Next]_vars

PublishedOnce == \A r \in Reqs : went[r] <= 1
OnePage == Cardinality(DOMAIN page) <= 1
TrueAnswers ==
  \A r \in Reqs : /\ say[r] = "published" => went[r] = 1
                  /\ say[r] = "refused" => went[r] = 0
DecidedOnWhatWasSeen == ~wrong
====
