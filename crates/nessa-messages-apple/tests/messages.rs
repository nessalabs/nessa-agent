use nessa_messages::{
    From, Library, Missing, NotSent, Outcome, PictureKind, ReactionKind, Refused, Sender, Time,
    Which,
};
use nessa_messages_apple::{OnThisMac, ThroughMessages};

mod support;
use support::{contact, email, phone, picture, Mac, Said};

struct Known {
    mac: Mac,
    satish: i64,
    satish_chat: i64,
    mia: i64,
    mia_mail: i64,
    mia_chat: i64,
    mia_mail_chat: i64,
    trip: i64,
}

fn known() -> Known {
    let mac = Mac::new();
    let book = mac.book(None);
    let kumar = contact(&book, "Satish", "Kumar", None);
    phone(&book, kumar, "(604) 555-0142");
    let rao = contact(&book, "Satish", "Rao", Some("Bhai"));
    phone(&book, rao, "+91 98200 55501");
    let cloud = mac.book(Some("B1"));
    let mia = contact(&cloud, "Mia", "Chen", None);
    phone(&cloud, mia, "778-555-0110");
    email(&cloud, mia, "mia.chen@example.com");
    let again = contact(&cloud, "Satish", "Kumar", None);
    phone(&cloud, again, "+1 604 555 0142");
    let satish = mac.handle("+16045550142");
    let satish_chat = mac.chat("iMessage;-;+16045550142", "", &[satish]);
    let mia = mac.handle("+17785550110");
    let mia_chat = mac.chat("iMessage;-;+17785550110", "", &[mia]);
    let mia_mail = mac.handle("mia.chen@example.com");
    let mia_mail_chat = mac.chat("iMessage;-;mia.chen@example.com", "", &[mia_mail]);
    let trip = mac.chat("iMessage;+;chat88", "Ski trip", &[satish, mia]);
    Known {
        mac,
        satish,
        satish_chat,
        mia,
        mia_mail,
        mia_chat,
        mia_mail_chat,
        trip,
    }
}

impl Known {
    fn read(&self) -> OnThisMac {
        OnThisMac::new(self.mac.home())
    }

    fn said(&self, id: &str, chat: i64, by: Option<i64>, at: &str, text: &str) {
        self.mac.say(Said {
            id,
            chat,
            by,
            at,
            styled: Some(text),
            ..Said::default()
        });
    }

    fn found(&self, which: Which) -> Vec<String> {
        let part = self.read().messages(&which).unwrap();
        part.items.into_iter().map(|message| message.id).collect()
    }
}

fn which() -> Which {
    Which {
        most: 20,
        ..Which::default()
    }
}

fn with(who: &str) -> Which {
    Which {
        with: Some(who.to_owned()),
        ..which()
    }
}

#[test]
fn spec_messages_001_what_is_missing_is_told_apart() {
    let nothing = tempfile::tempdir().unwrap();
    let missing = OnThisMac::new(nothing.path().to_owned()).missing();
    let expected = if cfg!(target_os = "macos") {
        Missing::Messages
    } else {
        Missing::Mac
    };
    assert_eq!(missing, Ok(Some(expected)));
    let refused = OnThisMac::new(nothing.path().to_owned()).chats(None, false, 5);
    assert_eq!(refused, Err(Refused::NotReady(expected)));
    assert_eq!(known().read().missing(), Ok(None));
}

#[test]
fn spec_messages_002_a_person_comes_with_every_address_and_the_latest_first() {
    let known = known();
    known.said("old", known.satish_chat, None, "2026-12-01 10:00", "hi");
    let (people, complete) = known.read().people("satish", 5).unwrap();
    assert!(complete);
    let names: Vec<_> = people.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["Satish Kumar", "Satish Rao"]);
    assert_eq!(people[0].addresses.len(), 1);
    assert_eq!(people[0].addresses[0].label.as_deref(), Some("mobile"));
    let last = people[0].last.as_ref().unwrap();
    assert_eq!(last.here, "Tue 2026-12-01 10:00");
    assert_eq!(people[1].last, None);

    let (mia, _) = known.read().people("chen mia", 5).unwrap();
    let addresses = mia[0].addresses.iter().map(|one| one.address.as_str());
    let addresses: Vec<_> = addresses.collect();
    assert_eq!(addresses, ["778-555-0110", "mia.chen@example.com"]);

    let called = |words| known.read().people(words, 5).unwrap().0[0].name.clone();
    assert_eq!(called("bhai"), "Satish Rao");
    assert_eq!(called("+16045550142"), "Satish Kumar");
    let bank = known.mac.handle("VM-HDFCBK");
    known.mac.chat("SMS;-;VM-HDFCBK", "", &[bank]);
    assert_eq!(called("hdfc"), "VM-HDFCBK");
    let (first, complete) = known.read().people("satish", 1).unwrap();
    assert_eq!((first.len(), complete), (1, false));
}

#[test]
fn spec_messages_003_a_number_two_contacts_share_gets_no_name() {
    let known = known();
    let book = known.mac.book(Some("B2"));
    let other = contact(&book, "Asha", "Kumar", None);
    phone(&book, other, "604 555 0142");
    known.said(
        "1",
        known.satish_chat,
        Some(known.satish),
        "2026-12-01 10:00",
        "hi",
    );
    let part = known.read().messages(&which()).unwrap();
    let from = From::Them {
        address: "+16045550142".to_owned(),
        name: None,
    };
    assert_eq!(part.items[0].from, from);
}

#[test]
fn spec_messages_005_someone_is_found_by_name_number_or_chat() {
    let known = known();
    known.said(
        "phone",
        known.mia_chat,
        Some(known.mia),
        "2026-12-29 10:05",
        "8pm",
    );
    known.said(
        "mail",
        known.mia_mail_chat,
        Some(known.mia_mail),
        "2026-12-28 18:20",
        "7:30",
    );
    known.said(
        "trip",
        known.trip,
        Some(known.mia),
        "2026-12-20 12:00",
        "Jan 16",
    );
    known.said(
        "satish",
        known.satish_chat,
        None,
        "2026-12-30 11:02",
        "tonight?",
    );
    assert_eq!(known.found(with("Mia")), ["phone", "mail", "trip"]);
    assert_eq!(known.found(with("778 555 0110")), ["phone"]);
    let asha = known.mac.handle("+16045550199");
    let climbers = known.mac.chat("iMessage;+;chat9", "Climbers", &[asha]);
    known.said("climb", climbers, Some(asha), "2026-12-01 08:00", "Sunday?");
    assert_eq!(known.found(with("604 555 0199")), ["climb"]);
    assert_eq!(
        known.found(with("iMessage;-;mia.chen@example.com")),
        ["mail"]
    );
    assert_eq!(known.found(with("ski")), ["trip"]);
    assert_eq!(
        known.found(which()),
        ["satish", "phone", "mail", "trip", "climb"]
    );
    for nobody in ["Priya", " ", ""] {
        let refused = known.read().messages(&with(nobody));
        assert_eq!(refused, Err(Refused::NobodyFound), "{nobody:?}");
    }
}

#[test]
fn spec_messages_006_days_and_minutes_are_this_computers() {
    let known = known();
    for (id, at) in [
        ("before", "2026-12-29 23:59"),
        ("first", "2026-12-30 00:00"),
        ("last", "2026-12-30 23:59"),
        ("after", "2026-12-31 00:00"),
    ] {
        known.said(id, known.satish_chat, None, at, "hi");
    }
    let between = |since: &str, until: &str| Which {
        since: Time::read(since),
        until: Time::read(until),
        ..which()
    };
    assert_eq!(
        known.found(between("2026-12-30", "2026-12-30")),
        ["last", "first"]
    );
    assert_eq!(
        known.found(between("2026-12-29 23:59", "2026-12-30 23:58")),
        ["first", "before"]
    );
    assert_eq!(
        known.found(between("2026-12-30 23:59", "2026-12-30 23:59")),
        ["last"]
    );
    let from_the_last = between("2026-12-31", "9999-12-31");
    assert_eq!(known.found(from_the_last), ["after"]);
    let summer = "2026-07-01 09:15";
    known.said("summer", known.satish_chat, None, summer, "hi");
    let part = known.read().messages(&between("2026-07-01", "2026-07-01"));
    assert_eq!(part.unwrap().items[0].at.here, format!("Wed {summer}"));
}

#[test]
fn spec_messages_007_words_are_searched_in_every_message() {
    let known = known();
    known.said(
        "old",
        known.satish_chat,
        None,
        "2026-03-01 10:00",
        "The CABIN key",
    );
    for minute in 0..30 {
        let at = format!("2026-12-30 10:{minute:02}");
        known.said(&format!("m{minute}"), known.trip, None, &at, "ok");
    }
    let search = |text: &str, most| Which {
        text: Some(text.to_owned()),
        most,
        ..which()
    };
    assert_eq!(known.found(search("cabin", 5)), ["old"]);
    let part = known.read().messages(&search("cabin", 1)).unwrap();
    assert_eq!(part.next, None);
    assert!(known.found(search("boat", 5)).is_empty());
}

#[test]
fn spec_messages_008_the_rest_follows_from_where_an_answer_stopped() {
    let known = known();
    for id in ["a", "b", "c", "d", "e"] {
        known.said(id, known.satish_chat, None, "2026-12-30 10:00", "hi");
    }
    let mut seen = Vec::new();
    let mut before = None;
    loop {
        let page = Which {
            before: before.take(),
            most: 2,
            ..which()
        };
        let part = known.read().messages(&page).unwrap();
        seen.extend(part.items.into_iter().map(|message| message.id));
        match part.next {
            Some(next) => before = Some(next),
            None => break,
        }
    }
    assert_eq!(seen, ["e", "d", "c", "b", "a"]);
    let gone = Which {
        before: Some("gone".to_owned()),
        ..which()
    };
    assert_eq!(known.read().messages(&gone), Err(Refused::NoSuchMessage));
}

#[test]
fn spec_messages_009_unread_counts_what_others_sent_and_was_not_read() {
    let known = known();
    known.said(
        "read",
        known.mia_chat,
        Some(known.mia),
        "2026-12-29 10:00",
        "hi",
    );
    known.said("mine", known.satish_chat, None, "2026-12-30 12:00", "hi");
    let unread = Said {
        id: "unread",
        chat: known.satish_chat,
        by: Some(known.satish),
        at: "2026-12-30 11:47",
        styled: Some("leaving at 4"),
        unread: true,
        ..Said::default()
    };
    known.mac.say(unread);
    known.mac.say(Said {
        id: "heart",
        reacts: Some((2000, "p:0/mine")),
        ..unread
    });
    let (chats, complete) = known.read().chats(None, false, 10).unwrap();
    assert!(complete);
    let told: Vec<_> = chats.iter().map(|c| (c.name.as_str(), c.unread)).collect();
    assert_eq!(told, [("Satish Kumar", 1), ("Mia Chen", 0)]);
    let newest = |at: usize| chats[at].newest.as_ref().map(|one| one.id.as_str());
    assert_eq!([newest(0), newest(1)], [Some("mine"), Some("read")]);
    let (chats, _) = known.read().chats(None, true, 10).unwrap();
    assert_eq!(chats.len(), 1);
    let told = known.read().messages(&which()).unwrap().items;
    let told: Vec<_> = told.iter().map(|m| (m.id.as_str(), m.unread)).collect();
    assert_eq!(
        told,
        [
            ("mine", false),
            ("heart", false),
            ("unread", true),
            ("read", false)
        ]
    );
    let only_unread = Which {
        unread: true,
        ..which()
    };
    assert_eq!(known.found(only_unread), ["unread"]);
}

#[test]
fn spec_messages_002_words_find_talks_however_old_they_are() {
    let known = known();
    known.said("old", known.mia_chat, None, "2019-01-02 10:00", "hi");
    known.said("trip", known.trip, None, "2020-01-02 10:00", "hi");
    known.said("new", known.satish_chat, None, "2026-12-30 12:00", "hi");
    let far = known.mac.handle("+442079460958");
    let far = known.mac.chat("any;-;+442079460958", "", &[far]);
    known.said("far", far, None, "2018-01-02 10:00", "hi");
    let both = [known.mia, known.satish];
    let both = known.mac.chat("any;+;chat90", "", &both);
    known.said("both", both, None, "2017-01-02 10:00", "hi");
    let about = |words: &str, most: usize| {
        let (chats, complete) = known.read().chats(Some(words), false, most).unwrap();
        let names: Vec<_> = chats.into_iter().map(|chat| chat.name).collect();
        (names, complete)
    };
    let all = |names: &[&str]| (names.iter().map(|&one| one.to_owned()).collect(), true);
    let (satish, trip, mia) = ("Satish Kumar", "Ski trip", "Mia Chen");
    let untitled = "Mia Chen, Satish Kumar";
    assert_eq!(about("chen MIA", 10), all(&[trip, mia, untitled]));
    assert_eq!(about("mia chen, SAT", 10), all(&[untitled]));
    assert_eq!(about("020 7946 0958", 10), all(&["+442079460958"]));
    assert_eq!(about("mia", 1), (vec![trip.to_owned()], false));
    assert_eq!(about("SKI", 10), all(&[trip]));
    assert_eq!(about("604-555 01", 10), all(&[satish, trip, untitled]));
    assert_eq!(about("778 555 0110", 10), all(&[trip, mia, untitled]));
    for nobody in ["nobody", "()", "example.com"] {
        assert_eq!(about(nobody, 10), all(&[]), "{nobody}");
    }
}

#[test]
fn spec_messages_010_a_reaction_given_again_is_told_and_one_bad_message_hides_no_talk() {
    let known = known();
    known.said("cabin", known.trip, None, "2026-12-20 12:15", "Booked");
    for (id, kind) in [("liked", 2001), ("back", 3001), ("again", 2001)] {
        known.mac.say(Said {
            id,
            chat: known.trip,
            by: Some(known.mia),
            reacts: Some((kind, "p:0/cabin")),
            at: "2026-12-20 12:18",
            ..Said::default()
        });
    }
    assert_eq!(known.found(which()), ["again", "cabin"]);
    let (before, _) = known.read().chats(None, false, 10).unwrap();
    assert_eq!(before[0].newest.as_ref().unwrap().id, "again");
    known.mac.lose_date("again");
    let (after, _) = known.read().chats(None, false, 10).unwrap();
    assert_eq!(after.len(), before.len());
    assert_eq!(after[0].id, before[0].id);
    assert!(after[0].newest.is_none());
}

#[test]
fn spec_messages_010_reactions_and_files_are_told_as_what_they_are() {
    let known = known();
    known.said(
        "cabin",
        known.trip,
        None,
        "2026-12-20 12:15",
        "Booked the cabin",
    );
    let by_mia = Said {
        chat: known.trip,
        by: Some(known.mia),
        at: "2026-12-20 12:16",
        ..Said::default()
    };
    known.mac.say(Said {
        id: "loved",
        text: Some("Loved “Booked the cabin”"),
        reacts: Some((2000, "p:0/cabin")),
        ..by_mia
    });
    known.mac.say(Said {
        id: "party",
        reacts: Some((2006, "bp:cabin")),
        emoji: Some("🎉"),
        at: "2026-12-20 12:17",
        ..by_mia
    });
    known.mac.say(Said {
        id: "liked",
        reacts: Some((2001, "p:0/cabin")),
        at: "2026-12-20 12:18",
        ..by_mia
    });
    known.mac.say(Said {
        id: "taken-back",
        reacts: Some((3001, "p:0/cabin")),
        at: "2026-12-20 12:18",
        ..by_mia
    });
    let talks = known.read().chats(None, false, 1).unwrap().0;
    assert_eq!(talks[0].newest.as_ref().unwrap().id, "party");
    known.mac.say(Said {
        id: "photo",
        text: Some("\u{fffc}Look"),
        file: Some("IMG_1.HEIC"),
        at: "2026-12-20 12:19",
        ..by_mia
    });
    let part = known.read().messages(&which()).unwrap();
    let [photo, party, loved, cabin] = &part.items[..] else {
        panic!("four messages, not {:?}", part.items);
    };
    assert_eq!(
        (photo.text.as_str(), photo.files[0].name.as_str()),
        ("Look", "IMG_1.HEIC")
    );
    assert_eq!(photo.files[0].path, None);
    let kept = known.mac.home().join("Library/Messages/Attachments/ab");
    std::fs::create_dir_all(&kept).unwrap();
    std::fs::write(kept.join("IMG_1.HEIC"), "").unwrap();
    let again = known.read().messages(&which()).unwrap();
    let there = kept.join("IMG_1.HEIC").display().to_string();
    assert_eq!(again.items[0].files[0].path, Some(there));
    let reaction = loved.reaction.as_ref().unwrap();
    assert_eq!(reaction.kind, ReactionKind::Loved);
    assert_eq!((reaction.to.as_str(), loved.text.as_str()), ("cabin", ""));
    let party = party.reaction.as_ref().unwrap();
    assert_eq!(
        (party.kind, party.emoji.as_deref()),
        (ReactionKind::Other, Some("🎉"))
    );
    assert_eq!(
        (&cabin.from, cabin.chat_name.as_str()),
        (&From::Me, "Ski trip")
    );
}

#[test]
fn spec_messages_011_reading_leaves_messages_and_contacts_as_they_were() {
    let known = known();
    known.said("1", known.satish_chat, None, "2026-12-30 10:00", "hi");
    let database = known.mac.home().join("Library/Messages/chat.db");
    let before = std::fs::read(&database).unwrap();
    known.found(which());
    known.read().chats(None, false, 5).unwrap();
    known.read().people("mia", 5).unwrap();
    assert_eq!(std::fs::read(&database).unwrap(), before);
}

#[test]
fn spec_messages_018_a_number_has_a_name_and_a_picture() {
    const JPEG: &[u8] = b"\xff\xd8\xffmia";
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nsam";
    let mac = Mac::new();
    let book = mac.book(None);
    let person = |name: &str, number: &str, kept: &[u8]| {
        let person = contact(&book, name, "Lee", None);
        phone(&book, person, number);
        picture(&book, person, kept);
    };
    let apart = "0F4C9A3E-7D52-4B1A-9C61-2E8D5A7B3C10";
    let folder = mac
        .home()
        .join("Library/Application Support/AddressBook/.AddressBook-v22_SUPPORT/_EXTERNAL_DATA");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(apart), PNG).unwrap();
    std::fs::write(mac.home().join("secret"), PNG).unwrap();
    let large = [&[1], JPEG, &vec![0; 256 * 1024][..]].concat();
    person("Mia", "604 555 0101", &[&[1], JPEG].concat());
    person(
        "Sam",
        "604 555 0102",
        &[&[2], apart.as_bytes(), &[0]].concat(),
    );
    person(
        "Ana",
        "604 555 0103",
        &[&[2], &b"../../../../../secret"[..]].concat(),
    );
    person("Bo", "604 555 0104", b"\x01<svg>");
    person("Cy", "604 555 0105", &large);
    person("Di", "604 555 0106", &[&[1], JPEG].concat());
    person("Ed", "604 555 0106", &[&[1], JPEG].concat());
    let library = OnThisMac::new(mac.home());
    let behind = |number: &str| {
        let behind = library.behind(number).unwrap();
        let kind = behind.picture.map(|picture| (picture.kind, picture.bytes));
        (behind.names.join(", "), kind)
    };
    let jpeg = Some((PictureKind::Jpeg, JPEG.to_vec()));
    assert_eq!(behind("+16045550101"), ("Mia Lee".to_owned(), jpeg));
    let png = Some((PictureKind::Png, PNG.to_vec()));
    assert_eq!(behind("+16045550102"), ("Sam Lee".to_owned(), png));
    for (number, name) in [
        ("+16045550103", "Ana Lee"),
        ("+16045550104", "Bo Lee"),
        ("+16045550105", "Cy Lee"),
        ("+16045550106", "Di Lee, Ed Lee"),
        ("+16045550107", ""),
    ] {
        assert_eq!(behind(number), (name.to_owned(), None));
    }
}

#[test]
fn spec_messages_018_somebody_saved_without_a_name_is_told_by_the_number() {
    const JPEG: &[u8] = b"\xff\xd8\xffmia";
    let known = known();
    let book = known.mac.book(Some("B2"));
    let unnamed = contact(&book, "", "", None);
    phone(&book, unnamed, "604 555 0177");
    picture(&book, unnamed, &[&[1], JPEG].concat());
    let library = OnThisMac::new(known.mac.home());
    let behind = library.behind("+16045550177").unwrap();
    assert_eq!(behind.names, ["+16045550177"]);
    assert_eq!(behind.picture.unwrap().bytes, JPEG);
    assert!(library.people("0177", 20).unwrap().0.is_empty());
}

#[test]
fn spec_messages_018_contacts_that_cannot_be_read_are_not_an_empty_answer() {
    let mac = Mac::new();
    let book = mac.book(None);
    let person = contact(&book, "Mia", "Lee", None);
    phone(&book, person, "604 555 0101");
    let library = OnThisMac::new(mac.home());
    assert_eq!(library.behind("+16045550101").unwrap().names, ["Mia Lee"]);
    let other = mac.book(Some("B1"));
    other.execute_batch("drop table ZABCDRECORD").unwrap();
    assert!(matches!(
        library.behind("+16045550101"),
        Err(Refused::Failed(_))
    ));
    assert!(library.chats(None, false, 5).is_ok());
}

#[cfg(unix)]
fn sent_by(mac: &Mac, to: &str, allowed: &str, sending: &str) -> (Outcome, Option<String>) {
    use std::{fs, os::unix::fs::PermissionsExt, time::Duration};

    let (program, said) = (mac.home().join("osascript"), mac.home().join("said"));
    let file = said.display();
    let script = format!(
        "#!/bin/sh\nif [ $# -eq 2 ]; then {allowed}; exit; fi\n\
         printf '%s|%s' \"$3\" \"$4\" > '{file}'\n{sending}\n"
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    let library = OnThisMac::new(mac.home());
    let through = ThroughMessages::new(program, library, Duration::from_millis(1500));
    (
        through.send(to, "On my \"way\" 🚲\n-e"),
        fs::read_to_string(said).ok(),
    )
}

#[cfg(unix)]
#[test]
fn spec_messages_019_a_text_goes_into_the_talk_there_is_or_else_to_the_address() {
    let known = known();
    let (satish, chat) = (known.satish, known.satish_chat);
    known.said("s1", chat, Some(satish), "2026-12-30 09:00", "Hi");
    let (outcome, said) = sent_by(&known.mac, "+1 (604) 555-0142", "echo 0", "echo 0");
    assert_eq!(outcome, Outcome::Sent);
    let words = "On my \"way\" 🚲\n-e";
    assert_eq!(said, Some(format!("iMessage;-;+16045550142|{words}")));
    let (outcome, said) = sent_by(&known.mac, "+16045550199", "echo 0", "echo 0");
    assert_eq!(
        (outcome, said),
        (Outcome::Sent, Some(format!("+16045550199|{words}")))
    );
    for (near, whom) in [
        ("604 555-0142", "6045550142"),
        ("+44 604 555 0142", "+446045550142"),
    ] {
        let (_, said) = sent_by(&known.mac, near, "echo 0", "echo 0");
        assert_eq!(said, Some(format!("{whom}|{words}")), "{near}");
    }
    let nowhere = Mac::new();
    let (outcome, said) = sent_by(&nowhere, "-e", "echo 0", "echo 0");
    assert!(matches!(outcome, Outcome::NotSent(NotSent::Failed(_))));
    assert_eq!(said, None);
}

#[cfg(unix)]
#[test]
fn spec_messages_019_it_says_not_sent_only_when_that_is_sure() {
    let mac = Mac::new();
    let ended = |allowed: &str, sending: &str| sent_by(&mac, "+16045550199", allowed, sending);
    let not = Outcome::NotSent;
    let denied = "printf '%s\\n' -1743 'Not authorized to send Apple events to Messages.'";
    assert_eq!(ended(denied, "echo 0"), (not(NotSent::NotAllowed), None));
    for stalls in ["", "exec >&- 2>&-; ", "echo 0; exec >&- 2>&-; "] {
        let stalled = format!("{stalls}exec /bin/sleep 60");
        let waits = ended(&stalled, "echo 0");
        assert_eq!(waits, (not(NotSent::WaitsForTheirYes), None), "{stalls}");
    }
    let (outcome, _) = ended("echo 0", "printf '%s\\n' -1728 'No participant.'");
    assert_eq!(outcome, not(NotSent::Failed("No participant.".to_owned())));
    for unsure in [
        "printf '%s\\n' -1712 'AppleEvent timed out.'",
        "printf '%s\\n' -1712 'Timed out after (-1728) and (-1743).'",
        "echo 'It said (-1728).' >&2; exit 1",
        "echo 'It said (-1743).'",
        "true",
    ] {
        let (outcome, _) = ended("echo 0", unsure);
        assert_eq!(outcome, Outcome::Unknown, "{unsure}");
    }
}
