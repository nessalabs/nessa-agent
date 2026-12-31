use crate::{
    chat_work::{files, press, write, Project, ONE, TWO},
    support::git,
};
use nessa_away::{
    application::{AskedTurn, CombineAsks, NotDone, Press, WorkDone},
    domain::AwayError,
};
use std::path::{Path, PathBuf};

const LEFT: &str = "1\n2\n3\n4\n5\n6\n7\n8\n9\n";

fn after(turn: &str) -> Press {
    Press {
        over: Some(turn.to_owned()),
        ..press("owner")
    }
}

impl Project {
    async fn clashes(&self) -> PathBuf {
        let copy = self.chat(ONE, "main").await;
        write(&copy, "lines.txt", &LEFT.replace('5', "the chat's"));
        write(&copy, "made.txt", "made\n");
        self.commits("lines.txt", &LEFT.replace('5', "somebody's"));
        copy
    }

    async fn asks(&self, how: &Press) -> CombineAsks {
        match self.own.add_work(ONE, how).await {
            Ok(WorkDone::Combines(asks)) => asks,
            other => panic!("{other:?}"),
        }
    }

    async fn open(&self) -> Option<Vec<String>> {
        let stands = self.own.work(ONE).await.unwrap().unwrap();
        stands.still_open.map(|open| open.marked)
    }
}

fn wrote(turn: &str) -> AskedTurn {
    AskedTurn {
        asked_in: press("owner").asked_in,
        turn: turn.to_owned(),
    }
}

fn combined(copy: &Path) -> String {
    let both = LEFT.replace('5', "both");
    write(copy, "lines.txt", &both);
    both
}

#[tokio::test]
async fn spec_combine_001_both_versions_are_in_the_folder() {
    let project = Project::new();
    let copy = project.clashes().await;
    let theirs = project.tip("main");
    let asks = project.asks(&press("owner")).await;
    assert_eq!(asks.marked, files(&["lines.txt"]));
    assert_eq!(asks.bare, files(&[]));
    assert_eq!(
        (asks.target.as_str(), asks.into.as_str()),
        (&*theirs, "main")
    );
    let both = std::fs::read_to_string(copy.join("lines.txt")).unwrap();
    let marks = format!(
        "<<<<<<< {}\nthe chat's\n=======\nsomebody's\n>>>>>>> {theirs}\n",
        asks.work
    );
    assert_eq!(both, LEFT.replace("5\n", &marks));
    assert_eq!(git(&copy, &["status", "--porcelain"]).trim(), "");
    let parents = git(&copy, &["rev-parse", "HEAD^1", "HEAD^2"]);
    assert_eq!(parents.trim(), format!("{}\n{theirs}", asks.work));
    assert_eq!(project.open().await, Some(files(&["lines.txt"])));
}

#[tokio::test]
async fn spec_combine_001_the_target_stays() {
    let project = Project::new();
    project.clashes().await;
    write(&project.world.project, "own.txt", "mine\n");
    let before = project.tip("main");
    project.asks(&press("owner")).await;
    assert_eq!(project.tip("main"), before);
    assert_eq!(project.git(&["status", "--porcelain"]), "?? own.txt");
    let theirs = LEFT.replace('5', "somebody's");
    assert_eq!(project.reads("lines.txt"), Some(theirs));
}

#[tokio::test]
async fn spec_combine_001_an_ignored_file_in_the_way() {
    let project = Project::new();
    let copy = project.clashes().await;
    let project_folder = &project.world.project;
    std::fs::create_dir_all(project_folder.join("out")).unwrap();
    project.commits("out/kept.txt", "somebody's\n");
    write(&copy, ".gitignore", "out/\n");
    std::fs::create_dir_all(copy.join("out")).unwrap();
    write(&copy, "out/kept.txt", "the chat's\n");
    let refused = project.own.add_work(ONE, &press("owner")).await;
    assert_eq!(refused, Err(NotDone::Conflict(files(&["lines.txt"]))));
    let kept = std::fs::read_to_string(copy.join("out/kept.txt")).unwrap();
    assert_eq!(kept, "the chat's\n");
    assert_eq!(project.open().await, None);
    assert_eq!(project.own.asked_to_combine(ONE), Ok(None));
}

#[tokio::test]
async fn spec_combine_001_each_step_is_written_down() {
    let project = Project::new();
    let copy = project.clashes().await;
    let asks = project.asks(&press("owner")).await;
    combined(&copy);
    let done = project.own.add_combined(ONE, &asks.turn).await;
    assert_eq!(done, Ok(WorkDone::Done));
    let notes = project.notes.0.lock().unwrap();
    let said = notes.iter().filter(|event| event.thread == ONE);
    let said: Vec<_> = said
        .map(|event| (event.action.as_ref(), event.cause.as_str()))
        .collect();
    let asked = format!("it conflicts; turn={}", asks.turn);
    let expected = [
        ("work_saved", "it is added"),
        ("target_taken_in", "it conflicts"),
        ("combining_asked", asked.as_str()),
        ("work_saved", "it is added"),
        ("work_added", "both versions are combined"),
    ];
    assert_eq!(said[said.len() - 5..], expected);
    assert!(notes.iter().all(|event| event.initiator == "owner"));
}

#[tokio::test]
async fn spec_combine_001_a_step_that_could_not_be_noted() {
    for action in ["target_taken_in", "combining_asked"] {
        let project = Project::new();
        let copy = project.clashes().await;
        *project.notes.1.lock().unwrap() = Some(action);
        let done = project.own.add_work(ONE, &press("owner")).await;
        let is_unrecorded = matches!(done, Err(NotDone::Unrecorded(AwayError::Unrecorded(_))));
        assert!(is_unrecorded, "{done:?}");
        *project.notes.1.lock().unwrap() = None;
        let asks = project.asks(&press("owner")).await;
        assert!(asks.turn.ends_with("-2"), "{}", asks.turn);
        let marks = std::fs::read_to_string(copy.join("lines.txt")).unwrap();
        assert_eq!(marks.matches("<<<<<<<").count(), 1);
        let notes = project.notes.0.lock().unwrap();
        let taken = notes.iter().filter(|one| one.action == "target_taken_in");
        assert_eq!(taken.count(), 1);
    }
}

#[tokio::test]
async fn spec_combine_002_names_files_without_marks() {
    let project = Project::new();
    project.commits("gone.txt", "both\n");
    project.commits("picture.png", "\0one");
    let copy = project.clashes().await;
    write(&copy, "gone.txt", "the chat's\n");
    write(&copy, "picture.png", "\0two");
    project.commits("picture.png", "\0three");
    project.git(&["rm", "-q", "gone.txt"]);
    project.git(&["commit", "-qm", "Somebody's own"]);
    let asks = project.asks(&press("owner")).await;
    assert_eq!(asks.marked, files(&["lines.txt"]));
    assert_eq!(asks.bare, files(&["gone.txt", "picture.png"]));
}

#[tokio::test]
async fn spec_combine_002_not_sent_then_asked_again() {
    let project = Project::new();
    let copy = project.clashes().await;
    let first = project.asks(&press("owner")).await;
    let head = git(&copy, &["rev-parse", "HEAD"]);
    let again = project.asks(&press("other")).await;
    assert_ne!(first.turn, again.turn);
    assert_eq!((first.work, first.marked), (again.work, again.marked));
    assert_eq!(git(&copy, &["rev-parse", "HEAD"]), head);
    let asked = project.own.asked_to_combine(ONE).unwrap().unwrap();
    assert_eq!((asked.asked_in.as_str(), asked.turn), (ONE, again.turn));
}

#[tokio::test]
async fn spec_combine_003_marks_never_land() {
    let project = Project::new();
    let copy = project.clashes().await;
    let before = project.tip("main");
    let asks = project.asks(&press("owner")).await;
    write(&copy, "more.txt", "more\n");
    let by_itself = project.own.add_combined(ONE, &asks.turn).await;
    assert_eq!(by_itself, Ok(WorkDone::NothingNew));
    let again = project.asks(&after(&asks.turn)).await;
    assert_eq!(again.marked, files(&["lines.txt"]));
    assert_eq!(project.tip("main"), before);
}

#[tokio::test]
async fn spec_combine_003_a_turn_that_failed_is_asked_again() {
    let project = Project::new();
    let copy = project.clashes().await;
    let first = project.asks(&press("owner")).await;
    let both = combined(&copy);
    let again = project.asks(&press("owner")).await;
    assert_eq!(again.marked, files(&[]));
    let late = project.own.add_combined(ONE, &first.turn).await;
    assert_eq!(late, Ok(WorkDone::NothingNew));
    let done = project.own.add_work(ONE, &after(&again.turn)).await;
    assert_eq!(done, Ok(WorkDone::Done));
    assert_eq!(project.reads("lines.txt"), Some(both));
}

#[tokio::test]
async fn spec_combine_003_a_mark_in_a_renamed_file() {
    let project = Project::new();
    let copy = project.clashes().await;
    let asks = project.asks(&press("owner")).await;
    std::fs::create_dir_all(copy.join("deep")).unwrap();
    std::fs::rename(copy.join("lines.txt"), copy.join("deep/other.txt")).unwrap();
    assert_eq!(project.open().await, Some(files(&["deep/other.txt"])));
    let again = project.asks(&after(&asks.turn)).await;
    assert_eq!(again.marked, files(&["deep/other.txt"]));
}

#[tokio::test]
async fn spec_combine_004_added_by_itself() {
    let project = Project::new();
    let copy = project.clashes().await;
    let asks = project.asks(&press("owner")).await;
    let both = combined(&copy);
    let done = project.own.add_combined(ONE, &asks.turn).await;
    assert_eq!(done, Ok(WorkDone::Done));
    assert_eq!(project.reads("lines.txt"), Some(both));
    assert_eq!(project.reads("made.txt").as_deref(), Some("made\n"));
    assert_eq!(project.stands(ONE).await, (false, true));
    assert_eq!(project.own.asked_to_combine(ONE), Ok(None));
    let again = project.own.add_combined(ONE, &asks.turn).await;
    assert_eq!(again, Ok(WorkDone::NothingNew));
}

#[tokio::test]
async fn spec_combine_004_a_file_without_marks_waits_for_the_person() {
    let project = Project::new();
    project.commits("picture.png", "\0one");
    let copy = project.chat(ONE, "main").await;
    write(&copy, "picture.png", "\0two");
    let before = project.commits("picture.png", "\0three");
    let asks = project.asks(&press("owner")).await;
    assert_eq!(asks.bare, files(&["picture.png"]));
    let by_itself = project.own.add_combined(ONE, &asks.turn).await;
    assert_eq!(by_itself, Ok(WorkDone::NothingNew));
    assert_eq!(project.tip("main"), before);
    let done = project.own.add_work(ONE, &after(&asks.turn)).await;
    assert_eq!(done, Ok(WorkDone::Done));
    assert_eq!(project.reads("picture.png").as_deref(), Some("\0two"));
}

#[tokio::test]
async fn spec_combine_004_a_new_clash_waits_for_the_person() {
    let project = Project::new();
    let copy = project.clashes().await;
    let asks = project.asks(&press("owner")).await;
    combined(&copy);
    let before = project.commits("lines.txt", &LEFT.replace('5', "somebody else's"));
    let by_itself = project.own.add_combined(ONE, &asks.turn).await;
    let clash = Err(NotDone::Conflict(files(&["lines.txt"])));
    assert_eq!(by_itself, clash);
    let last = project.notes.0.lock().unwrap().last().cloned().unwrap();
    let refused = (last.action.as_ref(), last.cause.as_str());
    assert_eq!(refused, ("work_added", "both versions are combined"));
    let stands = project.own.work(ONE).await.unwrap().unwrap();
    assert!(stands.still_open.unwrap().needs_press);
    let again = project.own.add_combined(ONE, &asks.turn).await;
    assert_eq!(again, Ok(WorkDone::NothingNew));
    assert_eq!(project.tip("main"), before);
    let next = project.asks(&after(&asks.turn)).await;
    assert_ne!(next.turn, asks.turn);
    assert_eq!(next.target, before);
    let both = combined(&copy);
    let done = project.own.add_combined(ONE, &next.turn).await;
    assert_eq!(done, Ok(WorkDone::Done));
    assert_eq!(project.reads("lines.txt"), Some(both));
}

#[tokio::test]
async fn spec_combine_005_undo_takes_the_combined_work_back() {
    let project = Project::new();
    let copy = project.clashes().await;
    let theirs = project.reads("lines.txt");
    let asks = project.asks(&press("owner")).await;
    let both = combined(&copy);
    let done = project.own.add_combined(ONE, &asks.turn).await;
    assert_eq!(done, Ok(WorkDone::Done));
    project.undoes(ONE).await;
    assert_eq!(project.reads("lines.txt"), theirs);
    assert_eq!(project.reads("made.txt"), None);
    project.adds(ONE).await;
    assert_eq!(project.reads("lines.txt"), Some(both));
    assert_eq!(project.reads("made.txt").as_deref(), Some("made\n"));
}

#[tokio::test]
async fn spec_combine_005_combined_after_an_undo() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "made\n");
    project.adds(ONE).await;
    project.undoes(ONE).await;
    write(&copy, "lines.txt", &LEFT.replace('5', "the chat's"));
    project.commits("lines.txt", &LEFT.replace('5', "somebody's"));
    let asks = project.asks(&press("owner")).await;
    let both = combined(&copy);
    let done = project.own.add_combined(ONE, &asks.turn).await;
    assert_eq!(done, Ok(WorkDone::Done));
    assert_eq!(project.reads("lines.txt"), Some(both));
    assert_eq!(project.reads("made.txt").as_deref(), Some("made\n"));
}

#[tokio::test]
async fn spec_combine_005_undone_while_it_was_combined() {
    let project = Project::new();
    let copy = project.chat(ONE, "main").await;
    write(&copy, "made.txt", "made\n");
    project.adds(ONE).await;
    write(&copy, "lines.txt", &LEFT.replace('5', "the chat's"));
    project.commits("lines.txt", &LEFT.replace('5', "somebody's"));
    let asks = project.asks(&press("owner")).await;
    let both = combined(&copy);
    project.undoes(ONE).await;
    assert_eq!(project.reads("made.txt"), None);
    let done = project.own.add_work(ONE, &after(&asks.turn)).await;
    assert_eq!(done, Ok(WorkDone::Done));
    assert_eq!(project.reads("lines.txt"), Some(both));
    assert_eq!(project.reads("made.txt").as_deref(), Some("made\n"));
}

#[tokio::test]
async fn spec_combine_005_two_that_combine_with_each_other() {
    let project = Project::new();
    let one = project.chat(ONE, "main").await;
    let two = project.chat(TWO, "main").await;
    write(&one, "lines.txt", &LEFT.replace('5', "one"));
    write(&two, "lines.txt", &LEFT.replace('5', "two"));
    project.adds(TWO).await;
    let asks = project.asks(&press("owner")).await;
    let both = combined(&one);
    let done = project.own.add_combined(ONE, &asks.turn).await;
    assert_eq!(done, Ok(WorkDone::Done));
    assert_eq!(project.reads("lines.txt"), Some(both));
    write(&two, "more.txt", "more\n");
    project.adds(TWO).await;
    assert_eq!(project.reads("more.txt").as_deref(), Some("more\n"));
}

#[tokio::test]
async fn spec_combine_003_a_commit_that_was_written_again() {
    for squashed in [false, true] {
        let project = Project::new();
        let copy = project.clashes().await;
        let before = project.tip("main");
        let asks = project.asks(&press("owner")).await;
        if squashed {
            git(&copy, &["reset", "-q", "--soft", &asks.work]);
            git(&copy, &["commit", "-qm", "Combined"]);
        } else {
            git(&copy, &["commit", "-q", "--amend", "-m", "Combined"]);
        }
        assert_eq!(project.open().await, Some(files(&["lines.txt"])));
        let by_itself = project.own.add_combined(ONE, &asks.turn).await;
        assert_eq!(by_itself, Ok(WorkDone::NothingNew));
        let mut next = project.asks(&after(&asks.turn)).await;
        assert_eq!(project.tip("main"), before);
        let both = combined(&copy);
        if squashed {
            next = project.asks(&after(&next.turn)).await;
            assert_eq!(next.target, before);
            combined(&copy);
        }
        let done = project.own.add_work(ONE, &after(&next.turn)).await;
        assert_eq!(done, Ok(WorkDone::Done));
        assert_eq!(project.reads("lines.txt"), Some(both));
        assert_eq!(project.own.asked_to_combine(ONE), Ok(None));
    }
}

#[tokio::test]
async fn spec_combine_003_a_combination_that_was_thrown_away() {
    let project = Project::new();
    let copy = project.clashes().await;
    let asks = project.asks(&press("owner")).await;
    git(&copy, &["reset", "-q", "--hard", &asks.work]);
    assert_eq!(project.open().await, None);
    let by_itself = project.own.add_combined(ONE, &asks.turn).await;
    assert_eq!(by_itself, Ok(WorkDone::NothingNew));
    let next = project.asks(&after(&asks.turn)).await;
    assert_eq!(next.marked, files(&["lines.txt"]));
}

#[tokio::test]
async fn spec_combine_003_settings_of_the_person() {
    let project = Project::new();
    let copy = project.clashes().await;
    for (name, value) in [
        ("merge.conflictStyle", "diff3"),
        ("submodule.recurse", "true"),
        ("color.ui", "always"),
        ("grep.lineNumber", "true"),
    ] {
        project.git(&["config", name, value]);
    }
    let asks = project.asks(&press("owner")).await;
    let marks = std::fs::read_to_string(copy.join("lines.txt")).unwrap();
    assert!(!marks.contains("|||"), "{marks}");
    assert_eq!(project.open().await, Some(files(&["lines.txt"])));
    combined(&copy);
    let done = project.own.add_combined(ONE, &asks.turn).await;
    assert_eq!(done, Ok(WorkDone::Done));
}

#[tokio::test]
async fn spec_combine_004_tried_once() {
    let project = Project::new();
    let copy = project.clashes().await;
    let before = project.tip("main");
    let asks = project.asks(&press("owner")).await;
    let early = project.own.add_combined(ONE, &asks.turn).await;
    assert_eq!(early, Ok(WorkDone::NothingNew));
    combined(&copy);
    let stands = project.own.work(ONE).await.unwrap().unwrap();
    assert!(stands.still_open.unwrap().needs_press);
    let late = project.own.add_combined(ONE, &asks.turn).await;
    assert_eq!(late, Ok(WorkDone::NothingNew));
    assert_eq!(project.tip("main"), before);
    let done = project.own.add_work(ONE, &after(&asks.turn)).await;
    assert_eq!(done, Ok(WorkDone::Done));
}

#[tokio::test]
async fn spec_combine_004_a_later_message_waits_for_the_person() {
    let project = Project::new();
    let copy = project.clashes().await;
    let asks = project.asks(&press("owner")).await;
    combined(&copy);
    project
        .own
        .person_wrote(ONE, &wrote(&asks.turn))
        .await
        .unwrap();
    project
        .own
        .person_wrote(TWO, &wrote("later"))
        .await
        .unwrap();
    let stands = project.own.work(ONE).await.unwrap().unwrap();
    assert!(!stands.still_open.unwrap().needs_press);
    project
        .own
        .person_wrote(ONE, &wrote("later"))
        .await
        .unwrap();
    let by_itself = project.own.add_combined(ONE, &asks.turn).await;
    assert_eq!(by_itself, Ok(WorkDone::NothingNew));
    let done = project.own.add_work(ONE, &after(&asks.turn)).await;
    assert_eq!(done, Ok(WorkDone::Done));
}

#[tokio::test]
async fn spec_combine_004_a_divider_that_was_left() {
    for (left, lands) in [(1, true), (2, false)] {
        let project = Project::new();
        let copy = project.chat(ONE, "main").await;
        write(&copy, "lines.txt", "Title\n=======\nthe chat's\n");
        project.commits("lines.txt", "somebody's\n");
        let before = project.tip("main");
        let asks = project.asks(&press("owner")).await;
        let text = "Title\n=======\nboth\n".to_owned() + &"=======\n".repeat(left - 1);
        write(&copy, "lines.txt", &text);
        let by_itself = project.own.add_combined(ONE, &asks.turn).await;
        if lands {
            assert_eq!(by_itself, Ok(WorkDone::Done));
            continue;
        }
        assert_eq!(by_itself, Ok(WorkDone::NothingNew));
        assert_eq!(project.tip("main"), before);
        let pressed = project.own.add_work(ONE, &after(&asks.turn)).await;
        assert_eq!(pressed, Ok(WorkDone::Done));
    }
}

#[tokio::test]
async fn spec_combine_004_marks_of_another_width() {
    for (left, lands) in [("", true), ("=======\n", true), ("=========\n", false)] {
        let project = Project::new();
        project.commits(".gitattributes", "lines.txt conflict-marker-size=9 -diff\n");
        let copy = project.clashes().await;
        let asks = project.asks(&press("owner")).await;
        assert_eq!(asks.marked, files(&["lines.txt"]));
        let marks = std::fs::read_to_string(copy.join("lines.txt")).unwrap();
        assert!(marks.contains("\n=========\n"), "{marks}");
        write(&copy, "lines.txt", &(LEFT.replace('5', "both") + left));
        let by_itself = project.own.add_combined(ONE, &asks.turn).await;
        let expected = match lands {
            true => WorkDone::Done,
            false => WorkDone::NothingNew,
        };
        assert_eq!(by_itself, Ok(expected), "{left:?}");
    }
}
