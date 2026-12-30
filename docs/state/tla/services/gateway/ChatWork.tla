----------------------------- MODULE ChatWork -----------------------------
EXTENDS Naturals, Sequences

Pieces == {"one", "two"}
Others == {"other"}
MaxSteps == 3

VARIABLES open, saved, tip, content, joined, others, landed, edit, steps, op,
          owed, lost, short, wrong
vars == <<open, saved, tip, content, joined, others, landed, edit, steps, op,
          owed, lost, short, wrong>>

Idle == [is |-> "idle"]

Init ==
  /\ open = {} /\ saved = {}
  /\ tip = 0 /\ content = {} /\ joined = {} /\ others = {} /\ landed = {}
  /\ edit = "none"
  /\ steps = <<>>
  /\ op = Idle
  /\ owed = 0
  /\ lost = FALSE /\ short = FALSE /\ wrong = FALSE

Combine(base, ours, theirs) == (ours \ (base \ theirs)) \cup (theirs \ base)

LandedSteps == {n \in 1..Len(steps) : steps[n].id \in landed}
HasLast == LandedSteps # {}
Last == steps[CHOOSE n \in LandedSteps : \A m \in LandedSteps : m <= n]

AgentWrites(piece) ==
  /\ op = Idle
  /\ piece \notin open \cup saved
  /\ piece = "two" => "one" \in open \cup saved
  /\ open' = open \cup {piece}
  /\ UNCHANGED <<saved, tip, content, joined, others, landed, edit, steps, op, owed, lost, short, wrong>>
SomeoneCommits(piece) ==
  /\ piece \notin others
  /\ others' = others \cup {piece} /\ content' = content \cup {piece} /\ tip' = tip + 1
  /\ UNCHANGED <<open, saved, joined, landed, edit, steps, op, owed, lost, short, wrong>>
PersonEdits ==
  /\ op.is = "written"
  /\ edit = "none" /\ edit' = "same file"
  /\ UNCHANGED <<open, saved, tip, content, joined, others, landed, steps, op, owed, lost, short, wrong>>
PersonFinishes ==
  /\ edit # "none" /\ edit' = "none"
  /\ UNCHANGED <<open, saved, tip, content, joined, others, landed, steps, op, owed, lost, short, wrong>>

BroughtBack ==
  IF HasLast /\ Last.kind = "undo"
    THEN Combine(Last.after, content, Last.before)
    ELSE content

IsSettled == owed = 0
Settle ==
  /\ op = Idle /\ ~IsSettled
  /\ owed' = 0
  /\ UNCHANGED <<open, saved, tip, content, joined, others, landed, edit, steps, op, lost, short, wrong>>

PlanAdd ==
  /\ op = Idle /\ IsSettled /\ Len(steps) < MaxSteps
  /\ saved' = saved \cup open /\ open' = {}
  /\ LET after == Combine(joined \cap saved', BroughtBack, saved')
         isNew == ~(saved' \subseteq joined) \/ (HasLast /\ Last.kind = "undo")
     IN op' = IF isNew
                THEN [is |-> "planned", kind |-> "add", tip |-> tip, work |-> saved',
                      before |-> content, after |-> after]
                ELSE Idle
  /\ UNCHANGED <<tip, content, joined, others, landed, edit, steps, owed, lost, short, wrong>>
PlanUndo ==
  /\ op = Idle /\ IsSettled /\ Len(steps) < MaxSteps
  /\ HasLast /\ Last.kind = "add"
  /\ op' = [is |-> "planned", kind |-> "undo", tip |-> tip, work |-> Last.after \ Last.before,
            before |-> content, after |-> Combine(Last.after, content, Last.before)]
  /\ UNCHANGED <<open, saved, tip, content, joined, others, landed, edit, steps, owed, lost, short, wrong>>

Step == [id |-> Len(steps) + 1, kind |-> op.kind, before |-> op.before, after |-> op.after]
WriteDown ==
  /\ op.is = "planned"
  /\ steps' = Append(steps, Step)
  /\ op' = [op EXCEPT !.is = "written"]
  /\ UNCHANGED <<open, saved, tip, content, joined, others, landed, edit, owed, lost, short, wrong>>

CanLand == tip = op.tip /\ edit # "same file"
Land ==
  /\ op.is = "written"
  /\ CanLand
  /\ landed' = landed \cup {Len(steps)}
  /\ owed' \in {owed, IF owed = 2 THEN 2 ELSE owed + 1}
  /\ tip' = tip + 1
  /\ content' = op.after
  /\ joined' = IF op.kind = "add" THEN joined \cup op.work ELSE joined
  /\ edit' = "none"
  /\ lost' = (lost \/ edit = "same file")
  /\ short' = (short \/ (op.kind = "add" /\ ~(op.work \subseteq content')))
  /\ wrong' = (wrong \/ (op.kind = "undo" /\ content' # content \ op.work))
  /\ op' = Idle
  /\ UNCHANGED <<open, saved, others, steps>>
Refuse ==
  /\ op.is = "written" /\ ~CanLand
  /\ op' = Idle
  /\ UNCHANGED <<open, saved, tip, content, joined, others, landed, edit, steps, owed, lost, short, wrong>>
NessaStops ==
  /\ op.is = "written"
  /\ op' = Idle
  /\ UNCHANGED <<open, saved, tip, content, joined, others, landed, edit, steps, owed, lost, short, wrong>>

Next ==
  \/ \E piece \in Pieces : AgentWrites(piece)
  \/ \E piece \in Others : SomeoneCommits(piece)
  \/ PersonEdits \/ PersonFinishes \/ Settle
  \/ PlanAdd \/ PlanUndo \/ WriteDown \/ Land \/ Refuse \/ NessaStops
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ owed \in 0..2
  /\ open \subseteq Pieces /\ saved \subseteq Pieces /\ others \subseteq Others
  /\ content \subseteq Pieces \cup Others /\ joined \subseteq Pieces
  /\ edit \in {"none", "same file"}
  /\ op.is \in {"idle", "planned", "written"}
  /\ Len(steps) <= MaxSteps
EditsStay == ~lost
CommitsStay == others \subseteq content
AddBringsAll == ~short
UndoTakesOnlyTheAdd == ~wrong
KnowsWhatLanded == landed \subseteq 1..Len(steps)
NoTurnMeanwhile == (op # Idle /\ op.kind = "add") => open = {}
OneAtMostIsUnnoted == owed <= 1
=============================================================================
