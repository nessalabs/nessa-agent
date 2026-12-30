----------------------------- MODULE ChatWork -----------------------------
EXTENDS Naturals, Sequences

Pieces == {"one", "two"}
Others == {"other one", "other two"}
MaxSteps == 4

VARIABLES open, saved, tip, content, joined, others, landed, edit, steps, op,
          lost, short, wrong
vars == <<open, saved, tip, content, joined, others, landed, edit, steps, op,
          lost, short, wrong>>

Idle == [is |-> "idle"]

Init ==
  /\ open = {} /\ saved = {}
  /\ tip = 0 /\ content = {} /\ joined = {} /\ others = {} /\ landed = {}
  /\ edit = "none"
  /\ steps = <<>>
  /\ op = Idle
  /\ lost = FALSE /\ short = FALSE /\ wrong = FALSE

Combine(base, ours, theirs) == (ours \ (base \ theirs)) \cup (theirs \ base)

LandedSteps == {n \in 1..Len(steps) : steps[n].id \in landed}
HasLast == LandedSteps # {}
Last == steps[CHOOSE n \in LandedSteps : \A m \in LandedSteps : m <= n]

AgentWrites(piece) ==
  /\ piece \notin open \cup saved
  /\ open' = open \cup {piece}
  /\ UNCHANGED <<saved, tip, content, joined, others, landed, edit, steps, op, lost, short, wrong>>
SomeoneCommits(piece) ==
  /\ piece \notin others
  /\ others' = others \cup {piece} /\ content' = content \cup {piece} /\ tip' = tip + 1
  /\ UNCHANGED <<open, saved, joined, landed, edit, steps, op, lost, short, wrong>>
PersonEdits(where) ==
  /\ edit = "none" /\ edit' = where
  /\ UNCHANGED <<open, saved, tip, content, joined, others, landed, steps, op, lost, short, wrong>>
PersonFinishes ==
  /\ edit # "none" /\ edit' = "none"
  /\ UNCHANGED <<open, saved, tip, content, joined, others, landed, steps, op, lost, short, wrong>>

SaveWork ==
  /\ op = Idle /\ Len(steps) < MaxSteps
  /\ saved' = saved \cup open /\ open' = {}
  /\ op' = [is |-> "saved"]
  /\ UNCHANGED <<tip, content, joined, others, landed, edit, steps, lost, short, wrong>>

BroughtBack ==
  IF HasLast /\ Last.kind = "undo"
    THEN Combine(Last.after, content, Last.before)
    ELSE content

PlanAdd ==
  /\ op.is = "saved"
  /\ LET after == Combine(joined \cap saved, BroughtBack, saved)
         isNew == ~(saved \subseteq joined) \/ (HasLast /\ Last.kind = "undo")
     IN op' = IF isNew
                THEN [is |-> "planned", kind |-> "add", tip |-> tip, work |-> saved,
                      before |-> content, after |-> after]
                ELSE Idle
  /\ UNCHANGED <<open, saved, tip, content, joined, others, landed, edit, steps, lost, short, wrong>>
PlanUndo ==
  /\ op = Idle /\ Len(steps) < MaxSteps
  /\ HasLast /\ Last.kind = "add"
  /\ op' = [is |-> "planned", kind |-> "undo", tip |-> tip, work |-> Last.after \ Last.before,
            before |-> content, after |-> Combine(Last.after, content, Last.before)]
  /\ UNCHANGED <<open, saved, tip, content, joined, others, landed, edit, steps, lost, short, wrong>>

Step == [id |-> Len(steps) + 1, kind |-> op.kind, before |-> op.before, after |-> op.after]
WriteDown ==
  /\ op.is = "planned"
  /\ steps' = Append(steps, Step)
  /\ op' = [op EXCEPT !.is = "written"]
  /\ UNCHANGED <<open, saved, tip, content, joined, others, landed, edit, lost, short, wrong>>

CanLand == tip = op.tip /\ edit # "same file"
Land ==
  /\ op.is = "written"
  /\ CanLand
  /\ landed' = landed \cup {Len(steps)}
  /\ tip' = tip + 1
  /\ content' = op.after
  /\ joined' = IF op.kind = "add" THEN joined \cup op.work ELSE joined
  /\ lost' = (lost \/ edit = "same file")
  /\ short' = (short \/ (op.kind = "add" /\ ~(op.work \subseteq content')))
  /\ wrong' = (wrong \/ (op.kind = "undo" /\ content' # content \ op.work))
  /\ op' = Idle
  /\ UNCHANGED <<open, saved, others, edit, steps>>
Refuse ==
  /\ op.is = "written" /\ ~CanLand
  /\ op' = Idle
  /\ UNCHANGED <<open, saved, tip, content, joined, others, landed, edit, steps, lost, short, wrong>>
NessaStops ==
  /\ op # Idle
  /\ op' = Idle
  /\ UNCHANGED <<open, saved, tip, content, joined, others, landed, edit, steps, lost, short, wrong>>

Next ==
  \/ \E piece \in Pieces : AgentWrites(piece)
  \/ \E piece \in Others : SomeoneCommits(piece)
  \/ \E where \in {"same file", "another file"} : PersonEdits(where)
  \/ PersonFinishes
  \/ SaveWork \/ PlanAdd \/ PlanUndo \/ WriteDown \/ Land \/ Refuse \/ NessaStops
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ open \subseteq Pieces /\ saved \subseteq Pieces /\ others \subseteq Others
  /\ content \subseteq Pieces \cup Others /\ joined \subseteq Pieces
  /\ edit \in {"none", "same file", "another file"}
  /\ op.is \in {"idle", "saved", "planned", "written"}
  /\ Len(steps) <= MaxSteps
EditsStay == ~lost
CommitsStay == others \subseteq content
AddBringsAll == ~short
UndoTakesOnlyTheAdd == ~wrong
KnowsWhatLanded == landed \subseteq 1..Len(steps)
=============================================================================
