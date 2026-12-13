---- MODULE NamedFileNudge ----
\* The gateway's nudge for one turn chain of one chat, and one path that
\* is a candidate: its final reply names it, or the chain's own file-writing
\* tools created it and the publish media-type owner makes it a document or
\* a page. A file the chain only edited is not a candidate unless named.
\* The nudge is a pure subscriber: the settled-turn
\* observer (extracted from thread reports) says when the chain settled,
\* and the chain's saved records say who started it, how it ended, whether
\* a question waits and what the chain published. When the chain is in
\* scope (the chat's owner started it, it ended Completed, no question
\* waits) and the path resolves to a regular file inside the chat's folder
\* that is not among the resolved paths of the chain's own publish_file
\* calls, the gateway queues one Nessa input asking the agent to publish
\* it. The gateway never publishes anything itself.
\* The chain's last invocation runs its after_invocation hook before its
\* settlement is saved, and a successor invocation (a resumed turn) can
\* still follow it; only the observer's look at the saved records says the
\* chain is over. The observer can give one settled chain to its
\* subscribers more than once. After the settle the agent's publish of the
\* file, in flight when the chain settled, can still land; the person can
\* queue an input; the lease can change; the gateway can restart, which
\* drops the nudge's progress in memory: a nudge lost in a crash is not
\* made again. What survives is the session: the queued input, kept under
\* the execution id nudge-{settled execution}, and the person's inputs.
\* Another path of the same reply goes into the same one nudge (up to 4
\* names), so one path stands for the nudge. A file already shown is not
\* asked about: one whose bytes are the newest version of any artifact the
\* conversation publishes, read under the submission lock from
\* published_files, so a reply that mentions an unchanged, shown file makes
\* no nudge.
EXTENDS Naturals

CONSTANTS MaxRestarts, MaxDeliveries

VARIABLES mode, origin, outcome, question, kind, pub, inFlight, pubName,
          otherSame, shown, found, doc, phase, inv, conts, person, lease, hook, readInv,
          queued, nudges, rec, restarts, deliveries
vars == <<mode, origin, outcome, question, kind, pub, inFlight, pubName,
          otherSame, shown, found, doc, phase, inv, conts, person, lease, hook, readInv,
          queued, nudges, rec, restarts, deliveries>>

\* origin: how the chain's first input arrived, from its saved turn
\*   origin. "person": the chat's owner; "grant": a person the chat is
\*   shared with; "agent": another turn's agent, a thread report included;
\*   "internal": the gateway, such as a background command's outcome;
\*   "event": an external event, auto-pick or an app; "nudge": a nudge.
\* outcome: how the chain ended. question: a question waits for the
\*   person when it settled.
\* kind: what FolderFiles resolves the path to. "inside": a regular file
\*   inside the chat's folder; "outside": outside it, or not a regular
\*   file; "nofolder": the chat has no folder on this gateway.
\* pub: the chain's own publish_file calls hold this resolved path.
\* inFlight: that publish_file was in flight when the chain settled.
\* pubName: the artifact name that publish gave: "path" its file name,
\*   "custom" another name.
\* otherSame: the chain published another file whose artifact name is the
\*   named file's name.
\* shown: the file's bytes are the newest version of an artifact the
\*   conversation publishes (published by any chain, under any name).
\* found: how the path became a candidate. "named": the final reply names
\*   it; "created": a completed write tool of the chain reported it with
\*   no old text and no earlier tool call in the conversation's record
\*   touched the same file; "edited": a write tool changed or overwrote a
\*   file the record had seen.
\* doc: the media type the publish owner reads from its extension is a
\*   document or a page.
\* phase: "ended" the last invocation's hook ran, its settlement not yet
\*   saved; "settled" the settlement is saved and nothing follows.
\* inv: the chain's invocations so far; the final reply is the last one's.
\* conts: a successor invocation already followed.
\* person: a person input (the owner or a grant, as turn origins read it;
\*   not a continuation, auto-pick or event) reached the conversation since
\*   the chain began. The model lets it arrive after the settle, the case
\*   only the submission lock catches; one that came during the chain is seen
\*   by the same read.
\* lease: the conversation's lease changed since the settle.
\* hook: the nudge's progress, in memory only: "idle", "given" (the
\*   observer gave it the chain), "checked", "done", "lost" (a restart
\*   dropped it).
\* readInv: the invocation whose reply the nudge read (ghost).
\* queued: the session holds an input under nudge-{settled execution}.
\* nudges: the inputs the gateway queued for this chain (ghost).
\* rec: what held when the nudge was queued (ghost).
Origins == {"person", "grant", "agent", "internal", "event", "nudge"}
Outcomes == {"Completed", "Stopped", "Failed"}
Kinds == {"inside", "outside", "nofolder"}
NoRec == [origin |-> "", outcome |-> "", question |-> FALSE, kind |-> "",
          found |-> "", doc |-> FALSE,
          pubAtSettle |-> FALSE, shown |-> FALSE, person |-> FALSE,
          lease |-> FALSE, readInv |-> 0]

\* mode: which part of the world moves, chosen once, so each part is
\* followed in full within the state bound. "scope": who started the
\* chain, how it ended and a waiting question. "file": the path's kind and
\* the chain's publishes. "timing": a successor invocation, the publish
\* landing, a person input, a lease change, a restart and a repeated
\* settle. "source": how the path became a candidate and its kind.
Modes == {"scope", "file", "timing", "source"}
Founds == {"named", "created", "edited"}

Init ==
  /\ mode \in Modes
  /\ IF mode = "scope"
     THEN /\ origin \in Origins /\ outcome \in Outcomes /\ question \in BOOLEAN
     ELSE /\ origin = "person" /\ outcome = "Completed" /\ question = FALSE
  /\ IF mode = "file"
     THEN /\ kind \in Kinds /\ pub \in BOOLEAN
          /\ inFlight \in IF pub THEN BOOLEAN ELSE {FALSE}
          /\ pubName \in IF pub THEN {"path", "custom"} ELSE {"path"}
          /\ otherSame \in BOOLEAN
          /\ shown \in BOOLEAN
     ELSE /\ kind = "inside" /\ pub = FALSE /\ pubName = "path"
          /\ otherSame = FALSE /\ shown = FALSE
          /\ inFlight \in IF mode = "timing" THEN BOOLEAN ELSE {FALSE}
  /\ IF mode = "source"
     THEN /\ found \in Founds /\ doc \in BOOLEAN
     ELSE /\ found = "named" /\ doc = FALSE
  /\ phase = "ended" /\ inv = 1 /\ conts = FALSE
  /\ person = FALSE /\ lease = FALSE
  /\ hook = "idle" /\ readInv = 0
  /\ queued = FALSE /\ nudges = 0 /\ rec = NoRec
  /\ restarts = 0 /\ deliveries = 0

\* Whether the chain had published the path when it settled. An in-flight
\* publish has not, yet: inFlight marks one that lands after the settle.
PubAtSettle == pub /\ ~inFlight

Fixed == <<mode, origin, outcome, question, kind, pubName, otherSame, shown,
           found, doc>>

\* The chain's settlement is saved; nothing follows it.
SettleSaved ==
  /\ phase = "ended"
  /\ phase' = "settled"
  /\ UNCHANGED <<Fixed, pub, inFlight, inv, conts, person, lease, hook,
                 readInv, queued, nudges, rec, restarts, deliveries>>

\* A successor invocation follows the one whose hook ran (a resumed turn):
\* the chain goes on, and its final reply will be the successor's.
Continue ==
  /\ mode = "timing" /\ phase = "ended" /\ ~conts
  /\ inv' = inv + 1 /\ conts' = TRUE
  /\ UNCHANGED <<Fixed, pub, inFlight, phase, person, lease, hook,
                 readInv, queued, nudges, rec, restarts, deliveries>>

\* The agent's publish_file, in flight when the chain settled, lands. It
\* records under the agent's own admission; nothing here decides it.
PublishLands ==
  /\ inFlight /\ ~pub
  /\ pub' = TRUE
  /\ UNCHANGED <<Fixed, inFlight, phase, inv, conts, person, lease, hook,
                 readInv, queued, nudges, rec, restarts, deliveries>>

\* The person queues an input on the conversation.
PersonQueues ==
  /\ mode = "timing" /\ phase = "settled" /\ ~person
  /\ person' = TRUE
  /\ UNCHANGED <<Fixed, pub, inFlight, phase, inv, conts, lease, hook,
                 readInv, queued, nudges, rec, restarts, deliveries>>

\* The conversation's lease changes (closed, reopened, taken over).
LeaseChanges ==
  /\ mode = "timing" /\ phase = "settled" /\ ~lease
  /\ lease' = TRUE
  /\ UNCHANGED <<Fixed, pub, inFlight, phase, inv, conts, person, hook,
                 readInv, queued, nudges, rec, restarts, deliveries>>

\* The settled-turn observer is the one source of "settled": it gives the
\* chain to its subscribers only once the settlement is saved.
ObserverSettled == phase = "settled"

\* The observer gives the chain to the nudge; the nudge reads the final
\* reply. It can give one settled chain again, as two looks that both see
\* it settled do.
Give ==
  /\ ObserverSettled
  /\ \/ hook = "idle"
     \/ hook = "done" /\ mode = "timing" /\ deliveries < MaxDeliveries
  /\ hook' = "given" /\ readInv' = inv
  /\ deliveries' = deliveries + 1
  /\ UNCHANGED <<Fixed, pub, inFlight, phase, inv, conts, person, lease,
                 queued, nudges, rec, restarts>>

\* Scope v1, from the chain's saved records.
\* The chat's owner started the chain.
OwnerStarted == origin = "person"
\* The chain's input is not a nudge.
NotANudge == origin # "nudge"
\* The chain ended Completed.
EndedCompleted == outcome = "Completed"
\* No question waits for the person.
NoQuestion == ~question
\* FolderFiles resolves the path to a regular file inside the chat's folder.
InFolder == kind = "inside"
\* The path is a candidate: named in the final reply, or a document or page
\* the chain's own write tools created.
Candidate == found = "named" \/ (found = "created" /\ doc)
\* The resolved path is among the chain's own publish_file resolved paths,
\* read now.
PublishedByChain == pub
\* Nothing newer than the settle: no person input queued, the same lease.
\* Read here only to save work; the queue decides again under the lock.
NoPerson == ~person
SameLease == ~lease

InScope == OwnerStarted /\ NotANudge /\ EndedCompleted /\ NoQuestion

\* The nudge's check, on the chain the observer gave it.
Check ==
  /\ hook = "given"
  /\ hook' = IF InScope /\ Candidate /\ InFolder /\ ~PublishedByChain /\ NoPerson /\ SameLease
             THEN "checked" ELSE "done"
  /\ UNCHANGED <<Fixed, pub, inFlight, phase, inv, conts, person, lease,
                 readInv, queued, nudges, rec, restarts, deliveries>>

\* Queueing, decided under the conversation's submission lock: dropped (and
\* audited) when a person input was queued or the lease changed since the
\* settle; answered by the input the session already holds under
\* nudge-{settled execution}; else queued.
QueueNoPerson == ~person
QueueSameLease == ~lease
\* The file's bytes are not the newest version of any published artifact.
QueueNotShown == ~shown
Held == queued

Queue ==
  /\ hook = "checked"
  /\ hook' = "done"
  /\ IF ~(QueueNoPerson /\ QueueSameLease /\ QueueNotShown) \/ Held THEN
       UNCHANGED <<queued, nudges, rec>>
     ELSE
       /\ queued' = TRUE
       /\ nudges' = nudges + 1
       /\ rec' = IF rec = NoRec
                 THEN [origin |-> origin, outcome |-> outcome,
                       question |-> question, kind |-> kind,
                       found |-> found, doc |-> doc,
                       pubAtSettle |-> PubAtSettle, shown |-> shown,
                       person |-> person,
                       lease |-> lease, readInv |-> readInv]
                 ELSE rec
  /\ UNCHANGED <<Fixed, pub, inFlight, phase, inv, conts, person, lease,
                 readInv, restarts, deliveries>>

\* The gateway stops and starts again after the chain settled: the nudge's
\* progress in memory is dropped, and the observer does not give a chain
\* settled before the start again. The session's inputs stay.
Restart ==
  /\ mode = "timing" /\ phase = "settled" /\ restarts < MaxRestarts
  /\ restarts' = restarts + 1
  /\ hook' = IF hook = "done" THEN "done" ELSE "lost"
  /\ UNCHANGED <<Fixed, pub, inFlight, phase, inv, conts, person, lease,
                 readInv, queued, nudges, rec, deliveries>>

Next ==
  \/ SettleSaved \/ Continue \/ PublishLands \/ PersonQueues \/ LeaseChanges
  \/ Give \/ Check \/ Queue \/ Restart

Spec == Init /\ [][Next]_vars

Made == nudges > 0

\* At most one nudge per turn chain, however often the observer gives it.
OneNudgePerChain == nudges <= 1

\* A nudge turn is never nudged.
NoNudgeForANudge == Made => rec.origin # "nudge"

\* Only a chain the chat's owner started is nudged: not a shared person's,
\* an agent's, a report's, an internal input's or an event's.
OnlyOwnerStartedTurns == Made => rec.origin = "person"

\* Only a chain that ended Completed is nudged.
OnlyCompleted == Made => rec.outcome = "Completed"

\* No nudge while a question waits for the person.
NotWhileQuestionWaits == Made => ~rec.question

\* No nudge is queued once a person input was queued since the settle.
NotAfterPerson == Made => ~rec.person

\* No nudge is queued once the lease changed since the settle.
NotAfterLeaseChange == Made => ~rec.lease

\* A nudge names only a file inside the chat's folder that the chain had
\* not published when it settled.
NamesOnlyUnpublishedInFolder == Made => rec.kind = "inside" /\ ~rec.pubAtSettle

\* A nudge names only a candidate: a file the final reply names, or a
\* document or page the chain created. An edited file, or a created file
\* that is not a document, is never asked about unless named.
OnlyCandidates ==
  Made => rec.found = "named" \/ (rec.found = "created" /\ rec.doc)

\* A file already shown, unchanged, is never asked about.
NotAlreadyShown == Made => ~rec.shown

\* The nudge read the chain's final reply: no invocation followed it.
ReadsTheFinalReply == Made => rec.readInv = inv

\* A settled chain in scope with a candidate inside the folder that the
\* chain never published, with no person input and the same lease, is
\* nudged once the nudge
\* is done with it, unless a restart dropped it.
NudgesEveryNamedFile ==
  (/\ hook = "done" /\ phase = "settled"
   /\ origin = "person" /\ outcome = "Completed" /\ ~question
   /\ (found = "named" \/ (found = "created" /\ doc))
   /\ kind = "inside" /\ ~pub /\ ~shown /\ ~person /\ ~lease) => queued
====
