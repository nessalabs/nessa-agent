---- MODULE ModelChangeSettle ----
\* One model change on one conversation, and the agent openings around it.
\* The model is two facts with two keepers: the history the agent wrote
\* (`sdk`) and the model metadata has committed (`meta`). An opening prepares
\* its agent from `meta`, and the history refuses one that disagrees with it.
\* The change is a request kept in metadata: pending from before the native
\* call until it is finished, applied or not. Between the native call and the
\* finish the two facts differ, so a pending request must be settled before
\* any agent opens: every opening path recovers it first. Finishing an
\* applied change also claims the conversation's usage-limit plan; that claim is optimistic, and a turn moving the history
\* in between makes it refuse. A refused claim is read again and asked again
\* up to Attempts times; a turn moves the history at most Moves times.
EXTENDS Naturals

CONSTANTS Attempts, Moves

VARIABLES meta, sdk, req, native, tries, moved, answer, opened
vars == <<meta, sdk, req, native, tries, moved, answer, opened>>

Init ==
  /\ meta = "old" /\ sdk = "old"
  /\ req = "none" /\ native = "none"
  /\ tries = 0 /\ moved = 0
  /\ answer = "none" /\ opened = "none"

TypeOK ==
  /\ meta \in {"old", "new"} /\ sdk \in {"old", "new"}
  /\ req \in {"none", "pending", "applied", "notApplied"}
  /\ native \in {"none", "applied", "refused", "uncertain"}
  /\ answer \in {"none", "applied", "notApplied", "uncertain"}
  /\ opened \in {"none", "ok", "refused"}

Begin ==
  /\ req = "none"
  /\ req' = "pending"
  /\ UNCHANGED <<meta, sdk, native, tries, moved, answer, opened>>

\* The native call: applied (the history records the new model), refused
\* before any effect, or its answer lost after it may have applied.
Native ==
  /\ req = "pending" /\ native = "none" /\ answer = "none"
  /\ \/ /\ native' = "applied" /\ sdk' = "new"
     \/ /\ native' = "refused" /\ UNCHANGED sdk
     \/ /\ native' = "uncertain" /\ sdk' \in {"old", "new"}
  /\ UNCHANGED <<meta, req, tries, moved, answer, opened>>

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
        /\ UNCHANGED <<meta, req, answer>>
     \/ /\ meta' = "new" /\ req' = "applied" /\ answer' = "applied"
        /\ UNCHANGED moved
  /\ UNCHANGED <<sdk, native, opened>>

GiveUp ==
  /\ req = "pending" /\ native = "applied" /\ answer = "none"
  /\ tries = Attempts
  /\ answer' = "uncertain"
  /\ UNCHANGED <<meta, sdk, req, native, tries, moved, opened>>

Refused ==
  /\ req = "pending" /\ native = "refused" /\ answer = "none"
  /\ req' = "notApplied" /\ answer' = "notApplied"
  /\ UNCHANGED <<meta, sdk, native, tries, moved, opened>>

Lost ==
  /\ req = "pending" /\ native = "uncertain" /\ answer = "none"
  /\ answer' = "uncertain"
  /\ UNCHANGED <<meta, sdk, req, native, tries, moved, opened>>

\* Recovery, run by every send, read and selection change before it opens:
\* the history says which model is in force, and metadata follows it.
Recover ==
  /\ req = "pending" /\ answer # "none"
  /\ meta' = sdk
  /\ req' = IF sdk = "new" THEN "applied" ELSE "notApplied"
  /\ UNCHANGED <<sdk, native, tries, moved, answer, opened>>

\* An agent opens from metadata's model. Every opening path (a send, a
\* read, a selection change, startup resumption) runs recovery first, so a
\* change still pending once its command answered is settled before the
\* agent is prepared. While its command is still running, that command holds
\* the live agent and nothing opens another.
Open ==
  /\ opened = "none"
  /\ req = "pending" => answer # "none"
  /\ LET settled == IF req = "pending" THEN sdk ELSE meta
     IN /\ meta' = settled
        /\ req' = IF req = "pending"
                     THEN IF sdk = "new" THEN "applied" ELSE "notApplied"
                     ELSE req
        /\ opened' = IF settled = sdk THEN "ok" ELSE "refused"
  /\ UNCHANGED <<sdk, native, tries, moved, answer>>

Next ==
  \/ Begin \/ Native \/ Claim \/ GiveUp \/ Refused \/ Lost
  \/ Recover \/ Open

\* No agent opens on a model its own history contradicts.
NoWrongModelOpen == opened # "refused"

\* A change the agent applied is answered applied while the history moved
\* fewer times than the attempts allow: a lost race is not an uncertain change.
AppliedIsAnsweredApplied ==
  (native = "applied" /\ Moves < Attempts) => answer \in {"none", "applied"}

\* Once settled, metadata names the model the history holds.
SettledAgrees == req \in {"applied", "notApplied"} => meta = sdk

Spec == Init /\ [][Next]_vars
====
