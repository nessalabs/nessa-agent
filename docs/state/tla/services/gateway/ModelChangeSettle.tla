---- MODULE ModelChangeSettle ----
\* One model change on one conversation, its fallback to a same-agent handoff,
\* and the agent openings around it.
\* The model is two facts with two keepers: the history the agent wrote
\* (`sdk`) and the model metadata has committed (`meta`). An opening prepares
\* its agent from `meta`, and the history refuses one that disagrees with it.
\* The change is a request kept in metadata (`req`): pending from before the
\* native call until it is finished — applied, not applied, or handed off to a
\* pending switch (`sw`) in one atomic transaction (T-fallback). Between the
\* native call and the finish the two facts differ, so a pending request must
\* be settled before any agent opens: every opening path recovers it first.
\* Finishing an applied change also claims the conversation's usage-limit plan
\* (one invalidation per selection; handing off M never invalidates); that claim
\* is optimistic, and a turn moving the history in between makes it refuse. A
\* refused claim is read again and asked again up to Attempts times; a turn
\* moves the history at most Moves times.
\* Resuming a pending request whose native observation is already `refused`
\* (S13, including after a transient fallback preflight error S5b) decides from
\* the stored row without replaying native control. Every retry of a settled
\* request reads the single selection resolver first and answers as settled.
EXTENDS Naturals

CONSTANTS Attempts, Moves

FallbackAtomic == TRUE               \* FALSE: T-fallback marks M handedOff without writing S
HandedOffSkipsInvalidation == TRUE   \* FALSE: handing off M records a usage-limit invalidation before S applies
ResumeFromRow == TRUE                \* FALSE: resuming a pending+refused row replays native control
ResolverFirst == TRUE                \* FALSE: a retry bypasses the resolver and answers a settled selection wrong
OpenAfterSettlement == TRUE          \* FALSE: opening can skip recovery of an uncertain observation
ResolveRefusalBeforeOpen == TRUE      \* FALSE: opening resolves a refused row from history instead of retrying preflight

VARIABLES meta, sdk, req, sw, native, tries, moved, answer, opened,
          invalidations, replayed, retryAnswer
vars == <<meta, sdk, req, sw, native, tries, moved, answer, opened,
          invalidations, replayed, retryAnswer>>

Init ==
  /\ meta = "old" /\ sdk = "old"
  /\ req = "none" /\ sw = "none" /\ native = "none"
  /\ tries = 0 /\ moved = 0
  /\ answer = "none" /\ opened = "none"
  /\ invalidations = 0 /\ replayed = FALSE /\ retryAnswer = "none"

TypeOK ==
  /\ meta \in {"old", "new"} /\ sdk \in {"old", "new"}
  /\ req \in {"none", "pending", "applied", "notApplied", "handedOff"}
  /\ sw \in {"none", "pending", "applied", "notApplied"}
  /\ native \in {"none", "applied", "refused", "uncertain"}
  /\ answer \in {"none", "applied", "notApplied", "uncertain"}
  /\ opened \in {"none", "ok", "refused"}
  /\ invalidations \in 0..2
  /\ replayed \in BOOLEAN
  /\ retryAnswer \in {"none", "applied", "notApplied"}

SettledOutcome ==
  IF req = "applied" \/ (req = "handedOff" /\ sw = "applied") THEN "applied"
  ELSE IF req = "notApplied" \/ (req = "handedOff" /\ sw = "notApplied") THEN "notApplied"
  ELSE "none"

Begin ==
  /\ req = "none"
  /\ req' = "pending"
  /\ UNCHANGED <<meta, sdk, sw, native, tries, moved, answer, opened,
                 invalidations, replayed, retryAnswer>>

\* The native call: applied (the history records the new model), refused
\* before any effect, or its answer lost after it may have applied.
Native ==
  /\ req = "pending" /\ native = "none" /\ answer = "none"
  /\ \/ /\ native' = "applied" /\ sdk' = "new"
     \/ /\ native' = "refused" /\ UNCHANGED sdk
     \/ /\ native' = "uncertain" /\ sdk' \in {"old", "new"}
  /\ UNCHANGED <<meta, req, sw, tries, moved, answer, opened,
                 invalidations, replayed, retryAnswer>>

\* The command finishes what its native call said. An applied change claims
\* the plan: it lands, or another turn moved the history since its read and
\* it is refused, and the facts are read again, until the attempts run out
\* and the change is answered uncertain, still pending for recovery.
Claim ==
  /\ req = "pending" /\ native = "applied" /\ answer = "none"
  /\ tries < Attempts
  /\ tries' = tries + 1
  /\ \/ /\ moved < Moves
        /\ moved' = moved + 1
        /\ UNCHANGED <<meta, req, answer, invalidations>>
     \/ /\ meta' = "new" /\ req' = "applied" /\ answer' = "applied"
        /\ invalidations' = invalidations + 1
        /\ UNCHANGED moved
  /\ UNCHANGED <<sdk, sw, native, opened, replayed, retryAnswer>>

GiveUp ==
  /\ req = "pending" /\ native = "applied" /\ answer = "none"
  /\ tries = Attempts
  /\ answer' = "uncertain"
  /\ UNCHANGED <<meta, sdk, req, sw, native, tries, moved, opened,
                 invalidations, replayed, retryAnswer>>

\* Ineligible refusal (S6, S7) or definitive fallback preflight refusal (S5a),
\* from either the initial call or S13 recovery of a pending+refused row.
Refused ==
  /\ req = "pending" /\ native = "refused" /\ answer \in {"none", "uncertain"}
  /\ req' = "notApplied" /\ answer' = "notApplied"
  /\ UNCHANGED <<meta, sdk, sw, native, tries, moved, opened,
                 invalidations, replayed, retryAnswer>>

\* S5b: transient fallback preflight failure leaves M pending+refused so a
\* retry or recovery re-enters S13 without replaying native control.
FallbackPreflightTransient ==
  /\ req = "pending" /\ native = "refused" /\ answer = "none"
  /\ answer' = "uncertain"
  /\ UNCHANGED <<meta, sdk, req, sw, native, tries, moved, opened,
                 invalidations, replayed, retryAnswer>>

\* S5 / S13: T-fallback transitions M to handedOff and inserts pending S in one
\* atomic transaction without invalidating the usage-limit plan.
Fallback ==
  /\ req = "pending" /\ native = "refused" /\ answer \in {"none", "uncertain"}
  /\ req' = "handedOff"
  /\ sw' = IF FallbackAtomic THEN "pending" ELSE sw
  /\ invalidations' = IF HandedOffSkipsInvalidation THEN invalidations ELSE invalidations + 1
  /\ UNCHANGED <<meta, sdk, native, tries, moved, answer, opened, replayed, retryAnswer>>

\* S13 mutation target: resuming a pending+refused row must never replay native control.
ReplayOnRefused ==
  /\ ~ResumeFromRow
  /\ req = "pending" /\ native = "refused" /\ answer = "uncertain" /\ ~replayed
  /\ replayed' = TRUE
  /\ UNCHANGED <<meta, sdk, req, sw, native, tries, moved, answer, opened,
                 invalidations, retryAnswer>>

\* S14: the pending switch's handoff lands in SDK history and metadata commits it
\* with one usage-limit invalidation.
SwitchApply ==
  /\ req = "handedOff" /\ sw = "pending"
  /\ sw' = "applied" /\ sdk' = "new" /\ meta' = "new" /\ answer' = "applied"
  /\ invalidations' = invalidations + 1
  /\ UNCHANGED <<req, native, tries, moved, opened, replayed, retryAnswer>>

\* S15: the pending switch does not land and settles notApplied.
SwitchNotApplied ==
  /\ req = "handedOff" /\ sw = "pending"
  /\ sw' = "notApplied" /\ answer' = "notApplied"
  /\ UNCHANGED <<meta, sdk, req, native, tries, moved, opened,
                 invalidations, replayed, retryAnswer>>

Lost ==
  /\ req = "pending" /\ native = "uncertain" /\ answer = "none"
  /\ answer' = "uncertain"
  /\ UNCHANGED <<meta, sdk, req, sw, native, tries, moved, opened,
                 invalidations, replayed, retryAnswer>>

\* Recovery, run by every send, read and selection change before it opens:
\* the history says which model is in force, and metadata follows it.
Recover ==
  /\ req = "pending" /\ answer # "none" /\ native # "refused"
  /\ meta' = sdk
  /\ req' = IF sdk = "new" THEN "applied" ELSE "notApplied"
  /\ invalidations' = IF sdk = "new" THEN invalidations + 1 ELSE invalidations
  /\ UNCHANGED <<sdk, sw, native, tries, moved, answer, opened, replayed, retryAnswer>>

\* S17: retrying a settled request consults the selection resolver first and
\* returns the settled outcome.
Retry ==
  /\ SettledOutcome # "none" /\ retryAnswer = "none"
  /\ retryAnswer' = IF ResolverFirst THEN SettledOutcome
                    ELSE IF SettledOutcome = "applied" THEN "notApplied" ELSE "applied"
  /\ UNCHANGED <<meta, sdk, req, sw, native, tries, moved, answer, opened,
                 invalidations, replayed>>

\* An agent opens from metadata's model. Every opening path (a send, a
\* read, a selection change, startup resumption) runs recovery first, so a
\* change still pending once its command answered is settled before the
\* agent is prepared. While its command is still running, that command holds
\* the live agent and nothing opens another.
Open ==
  /\ opened = "none"
  /\ sw # "pending"
  /\ \/ req # "pending"
     \/ /\ ~OpenAfterSettlement /\ req = "pending" /\ native = "uncertain" /\ answer = "uncertain"
     \/ /\ ~ResolveRefusalBeforeOpen /\ req = "pending" /\ native = "refused" /\ answer = "uncertain"
  /\ IF req = "pending" /\ native = "refused"
        THEN /\ req' = "notApplied" /\ opened' = "ok"
        ELSE /\ UNCHANGED req /\ opened' = IF meta = sdk THEN "ok" ELSE "refused"
  /\ UNCHANGED <<meta, sdk, sw, native, tries, moved, answer, invalidations, replayed, retryAnswer>>

Next ==
  \/ Begin \/ Native \/ Claim \/ GiveUp \/ Refused \/ FallbackPreflightTransient
  \/ Fallback \/ ReplayOnRefused \/ SwitchApply \/ SwitchNotApplied
  \/ Lost \/ Recover \/ Retry \/ Open

\* No agent opens on a model its own history contradicts.
NoWrongModelOpen == opened # "refused"

\* A change the agent applied is answered applied while the history moved
\* fewer times than the attempts allow: a lost race is not an uncertain change.
AppliedIsAnsweredApplied ==
  (native = "applied" /\ Moves < Attempts) => answer \in {"none", "applied"}

\* Once settled, metadata names the model the history holds.
SettledAgrees == req \in {"applied", "notApplied"} => meta = sdk

\* A handed-off model request always has its paired switch row.
HandedOffHasItsSwitch == req = "handedOff" => sw # "none"

\* One selection produces at most one usage-limit invalidation across live
\* application and fallback switch settlement.
OneInvalidationPerSelection == invalidations <= 1

\* A pending request whose native observation is already refused never replays
\* native control on retry or recovery (S13).
RefusedObservationNeverReplaysControl == ~replayed

\* A refused observation must pass through preflight before opening. The
\* terminal refusal records its answer, or fallback settles the switch.
RefusedObservationSettlesBeforeOpen ==
  (native = "refused" /\ opened # "none" /\ req = "notApplied") => answer = "notApplied"

\* A retry of a settled request always answers with the settled outcome.
RetryAnswersAsSettled == retryAnswer # "none" => retryAnswer = SettledOutcome

Spec == Init /\ [][Next]_vars
====
