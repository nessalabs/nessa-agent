use std::{collections::HashMap, sync::LazyLock};

use nessa_handover_core::{
    Back, Giver, GiverStep, Seat, SeatEvent, SeatStep, Stands, TakenBy, Theirs, Wish,
};

const COMPUTERS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Deleted {
    Nobody,
    Giver,
    Receiver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Message {
    Offer,
    Cancel,
    TakeBack,
    Taken,
    Accept(usize),
    Decline,
    Return(usize),
}

const MESSAGES: [Message; 9] = [
    Message::Offer,
    Message::Cancel,
    Message::TakeBack,
    Message::Taken,
    Message::Accept(0),
    Message::Accept(1),
    Message::Decline,
    Message::Return(0),
    Message::Return(1),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Cloud {
    stands: Stands,
    taken_by: Option<usize>,
    deleted: Deleted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct World {
    giver: Option<Giver>,
    giver_saw: Stands,
    took_in: bool,
    lost_theirs: bool,
    seats: [Option<Seat>; COMPUTERS],
    seats_saw: [(Stands, TakenBy); COMPUTERS],
    cloud: Cloud,
    sent: u16,
    is_broken: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Who {
    Giver,
    GiverAlone,
    Receiver(usize),
    Cloud,
    Fate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    None,
    OpensOnTheWord,
    OpensBeforeTheAnswer,
    ReturnsWhileOpen,
    AcceptsAfterCancel,
    ReturnsAfterTakeBack,
    TellsBeforeItIsSaved,
    ForgetsHeldCopies,
}

fn sent(world: &World, message: Message) -> bool {
    let at = MESSAGES.iter().position(|one| *one == message).unwrap();
    world.sent & (1 << at) != 0
}

fn send(mut world: World, message: Message) -> World {
    let at = MESSAGES.iter().position(|one| *one == message).unwrap();
    world.sent |= 1 << at;
    world
}

impl Cloud {
    fn hears(self, message: Message, fault: Fault) -> Self {
        let is_open = matches!(
            self.stands,
            Stands::Unknown | Stands::Packing | Stands::Waiting
        );
        let stands = match (message, self.stands) {
            (Message::Offer, Stands::Unknown) => Stands::Packing,
            (Message::Offer, Stands::Packing) => Stands::Waiting,
            (Message::Cancel, _) if is_open => Stands::Ended,
            (Message::Decline, Stands::Waiting) => Stands::Ended,
            (Message::Accept(by), Stands::Waiting) => return self.taken(by),
            (Message::Accept(by), Stands::Ended) if fault == Fault::AcceptsAfterCancel => {
                return self.taken(by);
            }
            (Message::TakeBack, Stands::Accepted) => Stands::TakenBack,
            (Message::Return(by), _) if self.taken_by != Some(by) => self.stands,
            (Message::Return(_), Stands::Accepted) => Stands::Returned(Back::Ready),
            (Message::Return(_), Stands::TakenBack) if fault == Fault::ReturnsAfterTakeBack => {
                Stands::Returned(Back::Ready)
            }
            (Message::Return(_), Stands::Returned(Back::Expired)) => {
                Stands::Returned(Back::Packing)
            }
            (Message::Return(_), Stands::Returned(Back::Packing)) => Stands::Returned(Back::Ready),
            (Message::Taken, Stands::Returned(back)) if back != Back::Lost => {
                Stands::Returned(Back::Taken)
            }
            (_, stands) => stands,
        };
        Self { stands, ..self }
    }

    fn taken(self, by: usize) -> Self {
        Self {
            stands: Stands::Accepted,
            taken_by: Some(by),
            ..self
        }
    }

    fn loses(self, deleted: Deleted) -> Self {
        let stands = match self.stands {
            Stands::Unknown => Stands::Unknown,
            Stands::Packing | Stands::Waiting | Stands::Accepted => Stands::Gone,
            Stands::Returned(back) if back != Back::Taken => Stands::Returned(Back::Lost),
            stands => stands,
        };
        Self {
            stands,
            deleted,
            ..self
        }
    }

    fn after_three_days(self) -> Self {
        let stands = match self.stands {
            Stands::Packing | Stands::Waiting => Stands::Ended,
            Stands::Returned(Back::Ready | Back::Packing) => Stands::Returned(Back::Expired),
            stands => stands,
        };
        Self { stands, ..self }
    }
}

fn start(is_broken: bool) -> World {
    World {
        giver: Some(Giver::new()),
        giver_saw: Stands::Unknown,
        took_in: false,
        lost_theirs: false,
        seats: [None; COMPUTERS],
        seats_saw: [(Stands::Unknown, TakenBy::Nobody); COMPUTERS],
        cloud: Cloud {
            stands: Stands::Unknown,
            taken_by: None,
            deleted: Deleted::Nobody,
        },
        sent: 0,
        is_broken,
    }
}

fn giver_acts(world: World, giver: Giver, fault: Fault, found: &mut Vec<(Who, World)>) {
    let me = Who::GiverAlone;
    found.push((
        me,
        World {
            giver_saw: world.cloud.stands,
            ..world
        },
    ));
    for wish in [Wish::Cancel, Wish::TakeBack] {
        let giver = Some(giver.wishes(wish));
        found.push((Who::Giver, World { giver, ..world }));
    }
    let theirs = match (world.took_in, world.is_broken) {
        (true, _) => Theirs::Saved,
        (_, true) => Theirs::Unreadable,
        _ => Theirs::Unread,
    };
    let drops = Some(Giver::restored(Wish::Nothing));
    let opens = World {
        giver: None,
        ..world
    };
    match giver.next(world.giver_saw, theirs) {
        GiverStep::Wait => {}
        GiverStep::Send => found.push((me, send(world, Message::Offer))),
        GiverStep::AskCancel if fault == Fault::OpensOnTheWord => {
            found.push((me, send(opens, Message::Cancel)));
        }
        GiverStep::AskCancel => found.push((me, send(world, Message::Cancel))),
        GiverStep::AskTakeBack => found.push((me, send(world, Message::TakeBack))),
        GiverStep::DropWish => found.push((
            me,
            World {
                giver: drops,
                ..world
            },
        )),
        GiverStep::TakeIn if fault == Fault::TellsBeforeItIsSaved => {
            found.push((me, send(world, Message::Taken)));
        }
        GiverStep::TakeIn if world.cloud.stands == Stands::Returned(Back::Ready) => {
            let took_in = true;
            found.push((me, World { took_in, ..world }));
        }
        GiverStep::TakeIn => {}
        GiverStep::SayTaken => found.push((me, send(world, Message::Taken))),
        GiverStep::GiveUpTheirs => {
            let lost_theirs = true;
            let gives_up = World {
                lost_theirs,
                ..world
            };
            found.push((me, send(gives_up, Message::Taken)));
        }
        GiverStep::Open => found.push((me, opens)),
    }
}

fn receiver_acts(world: World, at: usize, fault: Fault, found: &mut Vec<(Who, World)>) {
    let me = Who::Receiver(at);
    let is_seen = !matches!(world.cloud.stands, Stands::Unknown | Stands::Packing);
    let taken = match world.cloud.taken_by {
        None => TakenBy::Nobody,
        Some(by) if by == at => TakenBy::ThisComputer,
        Some(_) => TakenBy::Another,
    };
    let sits = |seat: Option<Seat>| {
        let mut after = world;
        after.seats[at] = seat;
        after
    };
    let looks = |mut after: World| {
        after.seats_saw[at] = (world.cloud.stands, taken);
        after
    };
    if is_seen {
        found.push((me, looks(world)));
    }
    let Some(seat) = world.seats[at] else {
        if world.cloud.stands == Stands::Waiting {
            found.push((me, looks(sits(Some(Seat::Held)))));
            found.push((me, send(world, Message::Decline)));
        }
        return;
    };
    if let Ok(returning) = seat.after(SeatEvent::HandsBack) {
        found.push((me, sits(Some(returning))));
        if fault == Fault::ReturnsWhileOpen {
            found.push((me, send(world, Message::Return(at))));
        }
    }
    let (saw, taken) = world.seats_saw[at];
    let after = |event| sits(Some(seat.after(event).unwrap()));
    match seat.next(saw, taken) {
        SeatStep::Rest => {}
        SeatStep::TakeIn if fault == Fault::OpensBeforeTheAnswer => {
            found.push((me, send(after(SeatEvent::Opened), Message::Accept(at))));
        }
        SeatStep::TakeIn => found.push((me, send(world, Message::Accept(at)))),
        SeatStep::Open => found.push((me, after(SeatEvent::Opened))),
        SeatStep::Erase if fault == Fault::ForgetsHeldCopies => {}
        SeatStep::Erase => found.push((me, sits(None))),
        SeatStep::SendBack => found.push((me, send(world, Message::Return(at)))),
        SeatStep::Shut => found.push((me, after(SeatEvent::IsShut))),
    }
}

fn rests_open(world: &World) -> bool {
    let is_lost = world.cloud.stands == Stands::Returned(Back::Lost);
    let is_theirs = world.cloud.deleted == Deleted::Giver && is_lost;
    world
        .seats
        .iter()
        .zip(world.seats_saw)
        .all(|(seat, (saw, taken))| {
            let shuts = seat.is_some_and(|seat| {
                seat.may_run()
                    && saw == world.cloud.stands
                    && seat.next(saw, taken) == SeatStep::Shut
            });
            !(is_theirs && shuts)
        })
}

fn follow(world: World, fault: Fault) -> Vec<(Who, World)> {
    let mut found = Vec::new();
    let deleted = world.cloud.deleted;
    if let Some(giver) = world.giver {
        if deleted != Deleted::Giver {
            giver_acts(world, giver, fault, &mut found);
        }
    }
    if deleted != Deleted::Receiver {
        for at in 0..COMPUTERS {
            receiver_acts(world, at, fault, &mut found);
        }
    }
    for message in MESSAGES.into_iter().filter(|one| sent(&world, *one)) {
        let by_the_deleted = match message {
            Message::Offer | Message::Cancel | Message::TakeBack | Message::Taken => Deleted::Giver,
            Message::Accept(_) | Message::Decline | Message::Return(_) => Deleted::Receiver,
        };
        if deleted == by_the_deleted {
            continue;
        }
        let cloud = world.cloud.hears(message, fault);
        found.push((Who::Cloud, World { cloud, ..world }));
    }
    let fates = [
        world.cloud.after_three_days(),
        world.cloud.loses(Deleted::Giver),
        world.cloud.loses(Deleted::Receiver),
    ];
    let happens = if deleted == Deleted::Nobody { 3 } else { 1 };
    for cloud in fates.into_iter().take(happens) {
        found.push((Who::Fate, World { cloud, ..world }));
    }
    for (_, after) in &mut found {
        if after.giver.is_none() {
            after.giver_saw = Stands::Unknown;
        }
        for at in 0..COMPUTERS {
            if after.seats[at].is_none() {
                after.seats_saw[at] = (Stands::Unknown, TakenBy::Nobody);
            }
        }
    }
    found.retain(|(_, after)| *after != world);
    found
}

fn breaks(world: &World) -> Option<&'static str> {
    let open = |seat: &Option<Seat>| seat.is_some_and(|seat| seat.may_run());
    let stands = world.cloud.stands;
    let is_away = stands == Stands::TakenBack || world.cloud.deleted == Deleted::Receiver;
    let theirs = world.seats.iter().filter(|seat| open(seat)).count();
    if theirs > 1 {
        return Some("two computers of the receiver write");
    }
    if world.giver.is_none() && theirs > 0 && !is_away {
        return Some("both people write");
    }
    let never_accepted = matches!(
        stands,
        Stands::Unknown | Stands::Packing | Stands::Waiting | Stands::Ended
    );
    if theirs > 0 && never_accepted {
        return Some("it opened before it was accepted");
    }
    if !rests_open(world) {
        return Some("a chat nobody else has is shut");
    }
    let came_back = stands == Stands::Returned(Back::Taken);
    if world.giver.is_none() && came_back && !world.took_in && !world.lost_theirs {
        return Some("work was lost without a word");
    }
    None
}

struct Graph {
    worlds: Vec<World>,
    steps: Vec<(usize, Who, usize)>,
}

fn everything(is_broken: bool, fault: Fault) -> Result<Graph, &'static str> {
    let first = start(is_broken);
    let mut graph = Graph {
        worlds: vec![first],
        steps: Vec::new(),
    };
    let mut known = HashMap::from([(first, 0)]);
    let mut at = 0;
    while let Some(world) = graph.worlds.get(at).copied() {
        if let Some(broken) = breaks(&world) {
            return Err(broken);
        }
        let has_ended = matches!(
            world.cloud.stands,
            Stands::TakenBack | Stands::Gone | Stands::Ended
        );
        for (who, next) in follow(world, fault) {
            if has_ended && next.cloud.stands != world.cloud.stands {
                return Err("an end changed");
            }
            let to = *known.entry(next).or_insert_with(|| {
                graph.worlds.push(next);
                graph.worlds.len() - 1
            });
            graph.steps.push((at, who, to));
        }
        at += 1;
    }
    Ok(graph)
}

fn can_all_reach(graph: &Graph, by: &[Who], goal: impl Fn(&World) -> bool) -> bool {
    let mut before = vec![Vec::new(); graph.worlds.len()];
    for (from, who, to) in &graph.steps {
        if by.contains(who) {
            before[*to].push(*from);
        }
    }
    let mut found: Vec<bool> = graph.worlds.iter().map(goal).collect();
    let mut waiting: Vec<usize> = (0..found.len()).filter(|at| found[*at]).collect();
    while let Some(at) = waiting.pop() {
        for earlier in &before[at] {
            if !found[*earlier] {
                found[*earlier] = true;
                waiting.push(*earlier);
            }
        }
    }
    found.into_iter().all(|one| one)
}

fn is_stuck(graph: &Graph) -> Option<&'static str> {
    let giver = can_all_reach(graph, &[Who::Giver, Who::GiverAlone, Who::Cloud], |world| {
        world.giver.is_none() || world.cloud.deleted == Deleted::Giver
    });
    if !giver {
        return Some("the giver can't get it back alone");
    }
    for at in 0..COMPUTERS {
        let settles = can_all_reach(graph, &[Who::Receiver(at), Who::Cloud], |world| {
            world.seats[at] != Some(Seat::Held) || world.cloud.deleted == Deleted::Receiver
        });
        if !settles {
            return Some("a copy is left");
        }
    }
    let saved = can_all_reach(graph, &[Who::Cloud, Who::GiverAlone], |world| {
        !world.took_in || world.giver.is_none() || world.cloud.deleted == Deleted::Giver
    });
    if !saved {
        return Some("saved work waits for a wish");
    }
    let arrives = can_all_reach(
        graph,
        &[
            Who::Receiver(0),
            Who::Receiver(1),
            Who::Giver,
            Who::GiverAlone,
            Who::Cloud,
        ],
        |world| {
            !world.seats.contains(&Some(Seat::Returning)) || world.cloud.deleted != Deleted::Nobody
        },
    );
    (!arrives).then_some("what was handed back never arrives")
}

fn check(is_broken: bool, fault: Fault) -> Result<usize, &'static str> {
    let graph = everything(is_broken, fault)?;
    is_stuck(&graph).map_or(Ok(graph.worlds.len()), Err)
}

static WHEN_IT_OPENS: LazyLock<Result<usize, &str>> = LazyLock::new(|| check(false, Fault::None));

fn holds_unless(mistakes: &[(Fault, &str)]) {
    let worlds = WHEN_IT_OPENS.unwrap();
    assert!(worlds > 10_000, "{worlds}");
    for (fault, broken) in mistakes {
        assert_eq!(check(false, *fault).err(), Some(*broken), "{fault:?}");
    }
}

#[test]
fn spec_handover_001_never_both_in_any_order() {
    holds_unless(&[
        (Fault::OpensOnTheWord, "both people write"),
        (Fault::ReturnsWhileOpen, "both people write"),
    ]);
}

#[test]
fn spec_handover_002_opens_only_once_accepted() {
    let broken = "it opened before it was accepted";
    holds_unless(&[(Fault::OpensBeforeTheAnswer, broken)]);
}

#[test]
fn spec_handover_003_the_giver_gets_it_back_alone() {
    holds_unless(&[]);
}

#[test]
fn spec_handover_003_also_when_what_came_back_never_opens() {
    let worlds = check(true, Fault::None).unwrap();
    assert!(worlds > 10_000, "{worlds}");
}

#[test]
fn spec_handover_004_an_end_never_changes() {
    holds_unless(&[
        (Fault::AcceptsAfterCancel, "an end changed"),
        (Fault::ReturnsAfterTakeBack, "an end changed"),
    ]);
}

#[test]
fn spec_handover_005_no_work_is_lost_without_a_word() {
    let broken = "work was lost without a word";
    holds_unless(&[(Fault::TellsBeforeItIsSaved, broken)]);
}

#[test]
fn spec_handover_006_no_copy_is_left() {
    holds_unless(&[(Fault::ForgetsHeldCopies, "a copy is left")]);
}
