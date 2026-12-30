------------------------- MODULE ChatWorkCard -------------------------
EXTENDS Naturals

VARIABLES inside, rev, shown, latest, reads, doing, nets, others, older, lost, unsure

vars == <<inside, rev, shown, latest, reads, doing, nets, others, older, lost, unsure>>

Changes == {"add", "undo"}
Told == [inside: BOOLEAN, rev: 0..4]
Nothing == [inside |-> FALSE, rev |-> 0]

TypeOK ==
    /\ inside \in BOOLEAN /\ rev \in 1..4
    /\ shown \in Told
    /\ latest \in 0..4
    /\ reads \subseteq [ticket: 1..4, told: Told]
    /\ doing \in Changes \cup {"none"}
    /\ nets \in Changes \cup {"none"}
    /\ others \in 0..1
    /\ older \in BOOLEAN
    /\ lost \in BOOLEAN
    /\ unsure \in BOOLEAN

Init ==
    /\ inside = FALSE /\ rev = 1 /\ shown = Nothing /\ latest = 0 /\ reads = {}
    /\ doing = "none" /\ nets = "none" /\ others = 0 /\ older = FALSE /\ lost = FALSE
    /\ unsure = FALSE

ReadsNow(ticket) ==
    reads \cup {[ticket |-> ticket, told |-> [inside |-> inside, rev |-> rev]]}

Read ==
    /\ latest < 3
    /\ latest' = latest + 1
    /\ reads' = ReadsNow(latest + 1)
    /\ lost' = (lost /\ nets # "none") /\ unsure' = FALSE
    /\ UNCHANGED <<inside, rev, shown, doing, nets, others, older>>

IsTold(read) ==
    /\ read \in reads
    /\ reads' = reads \ {read}
    /\ IF read.ticket = latest
       THEN /\ shown' = read.told
            /\ older' = (older \/ read.told.rev < shown.rev)
            /\ unsure' = FALSE
       ELSE UNCHANGED <<shown, older, unsure>>
    /\ UNCHANGED <<inside, rev, latest, doing, nets, others, lost>>

Fails(read) ==
    /\ read \in reads /\ read.ticket = latest /\ others = 0
    /\ reads' = reads \ {read}
    /\ unsure' = TRUE
    /\ UNCHANGED <<inside, rev, shown, latest, doing, nets, others, older, lost>>

Ask(change) ==
    /\ shown.rev > 0 /\ doing = "none" /\ nets = "none" /\ latest < 3
    /\ change = IF shown.inside THEN "undo" ELSE "add"
    /\ doing' = change /\ nets' = change /\ unsure' = FALSE
    /\ UNCHANGED <<inside, rev, shown, latest, reads, others, older, lost>>

Lands ==
    /\ nets # "none"
    /\ nets' = "none"
    /\ LET now == nets = "add" IN
        \/ /\ inside # now /\ rev < 4 /\ inside' = now /\ rev' = rev + 1
        \/ UNCHANGED <<inside, rev>>
    /\ UNCHANGED <<shown, latest, reads, doing, others, older, lost, unsure>>

Ends ==
    /\ doing # "none" /\ nets = "none"
    /\ doing' = "none"
    /\ latest' = latest + 1
    /\ reads' = ReadsNow(latest + 1)
    /\ UNCHANGED <<inside, rev, shown, nets, others, older, lost, unsure>>

GetsNoAnswer ==
    /\ doing # "none" /\ ~lost
    /\ doing' = "none" /\ lost' = TRUE
    /\ latest' = latest + 1
    /\ reads' = ReadsNow(latest + 1)
    /\ UNCHANGED <<inside, rev, shown, nets, others, older, unsure>>

Somebody ==
    /\ others = 0 /\ rev < 4 /\ nets = "none"
    /\ others' = 1 /\ inside' = ~inside /\ rev' = rev + 1
    /\ UNCHANGED <<shown, latest, reads, doing, nets, older, lost, unsure>>

Next ==
    \/ Read
    \/ \E read \in reads: IsTold(read) \/ Fails(read)
    \/ \E change \in Changes: Ask(change)
    \/ Lands
    \/ Ends
    \/ GetsNoAnswer
    \/ Somebody

Spec == Init /\ [][Next]_vars

NeverOlder == ~older

SaysWhatIs ==
    (doing = "none" /\ nets = "none" /\ reads = {} /\ others = 0 /\ latest > 0 /\ ~lost
        /\ ~unsure)
        => (shown.inside = inside /\ shown.rev = rev)

ShutWhileOnItsWay == (nets # "none" /\ ~lost) => doing = nets

=============================================================================
