use super::*;
use nessa_changes::domain::blob_id;
use nessa_changes::domain::ObjectFormat;
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::PermissionsExt;

const SEEDS: u64 = 8;
const TURNS: usize = 10;
const NAMES: [&str; 13] = [
    "a.txt",
    "b.txt",
    "deep/er/c.txt",
    "deep/d.txt",
    "deep",
    "na me.txt",
    "naïve-名.txt",
    "-dash",
    "quo\"te.txt",
    "back\\slash",
    "new\nline.txt",
    ".hidden",
    "seen.log",
];

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % u64::try_from(sides).unwrap()).unwrap()
    }

    fn name(&mut self) -> &'static str {
        NAMES[self.roll(NAMES.len())]
    }
}

type Files = BTreeMap<String, (u32, Vec<u8>)>;

fn files_in(root: &Path) -> Files {
    fn walk(root: &Path, folder: &Path, found: &mut Files) {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let (path, kind) = (entry.path(), entry.file_type().unwrap());
            let name = path.strip_prefix(root).unwrap().to_str().unwrap();
            if name == ".git" {
                continue;
            }
            if kind.is_dir() {
                walk(root, &path, found);
            } else if kind.is_symlink() {
                let to = std::fs::read_link(&path).unwrap();
                let to = to.to_str().unwrap().as_bytes().to_vec();
                found.insert(name.into(), (0o120_000, to));
            } else {
                let can_run = entry.metadata().unwrap().permissions().mode() & 0o100 != 0;
                let mode = if can_run { 0o100_755 } else { 0o100_644 };
                found.insert(name.into(), (mode, std::fs::read(&path).unwrap()));
            }
        }
    }
    let mut found = Files::new();
    walk(root, root, &mut found);
    found
}

fn differ(before: &Files, after: &Files) -> BTreeSet<String> {
    let names: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    let differ = names
        .into_iter()
        .filter(|name| before.get(*name) != after.get(*name));
    differ.cloned().collect()
}

fn clear(root: &Path, name: &str) {
    let mut at = root.to_path_buf();
    for part in Path::new(name) {
        at.push(part);
        match std::fs::symlink_metadata(&at) {
            Ok(found) if at == root.join(name) && found.is_dir() => {
                std::fs::remove_dir_all(&at).unwrap();
            }
            Ok(found) if !found.is_dir() => std::fs::remove_file(&at).unwrap(),
            _ => {}
        }
    }
}

fn tries(root: &Path, args: &[&str]) {
    let _ = Command::new("git")
        .current_dir(root)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

fn touch_something(root: &Path, dice: &mut Dice) {
    let name = dice.name();
    let at = root.join(name);
    match dice.roll(14) {
        0..=4 => {
            clear(root, name);
            let lines = (0..dice.roll(4)).map(|_| format!("line {}\n", dice.roll(5)));
            write(root, name, lines.collect::<String>().as_bytes());
        }
        5 => clear(root, name),
        6 => {
            clear(root, name);
            write(root, name, &[0, 159, 146, 150, b'\r', b'\n']);
        }
        7 if at.is_file() => {
            let mode = [0o644, 0o755][dice.roll(2)];
            std::fs::set_permissions(&at, PermissionsExt::from_mode(mode)).unwrap();
        }
        8 => {
            clear(root, name);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::os::unix::fs::symlink("b.txt", at).unwrap();
        }
        9 => {
            let to = dice.name();
            if at.is_file() && !to.starts_with(name) && !name.starts_with(to) {
                clear(root, to);
                std::fs::create_dir_all(root.join(to).parent().unwrap()).unwrap();
                std::fs::rename(&at, root.join(to)).unwrap();
            }
        }
        10 => {
            tries(root, &["add", "-A"]);
            tries(root, &["commit", "-qm", "the agent's"]);
        }
        11 => tries(root, &["add", "-A"]),
        12 => tries(root, &["stash", "-u"]),
        13 => tries(root, &["checkout", "-qf", ["main", "other"][dice.roll(2)]]),
        _ => {}
    }
}

fn what_git_says(root: &Path) -> String {
    [
        &["status", "--porcelain=v2", "--branch"][..],
        &["ls-files", "--stage"],
        &["stash", "list"],
        &["branch", "--all", "-v"],
        &["reflog", "--all"],
        &["log", "--branches", "--oneline"],
    ]
    .map(|args| git(root, args))
    .join("\n--\n")
}

struct Told {
    turn: TurnName,
    before: Files,
    after: Files,
}

fn without_ignored(mut files: Files) -> Files {
    files.retain(|name, _| !name.ends_with(".log"));
    files
}

async fn holds(chats: &Chats, told: &Told, seed: u64) {
    let ready = chats.ready(&told.turn).await;
    let at = format!("seed {seed}, {}", told.turn.turn());
    let mut seen = BTreeSet::new();
    for file in ready.listing.files() {
        let (path, old) = (file.path.as_str(), file.old_path.as_ref());
        seen.insert(path.to_owned());
        let before = old.map_or(path, |old| old.as_str());
        if before != path && !told.after.contains_key(before) {
            seen.insert(before.to_owned());
        }
        let sides = [
            (
                file.old_blob.as_ref(),
                told.before.get(before),
                file.old_mode,
            ),
            (file.new_blob(), told.after.get(path), file.new_mode),
        ];
        for (kept, was, mode) in sides {
            let was = was.map(|(mode, bytes)| (blob_id(ObjectFormat::Sha1, bytes), *mode));
            let kept = kept.map(|kept| (kept.clone(), mode));
            assert_eq!(kept, was, "{at}: {path}");
        }
    }
    let changed = differ(&told.before, &told.after);
    let (cannot_be_named, changed) = changed.into_iter().partition(|path| path.contains('\\'));
    let _: &BTreeSet<String> = &cannot_be_named;
    assert_eq!(seen, changed, "{at}: which files");
    let is_whole = ready.turn.as_ref().unwrap().is_whole;
    if !cannot_be_named.is_empty() {
        assert!(!is_whole, "{at}: a file it can't name changed");
    }
    if !told
        .before
        .keys()
        .chain(told.after.keys())
        .any(|path| path.contains('\\'))
    {
        assert!(is_whole, "{at}: all was kept");
    }
}

async fn storm(seed: u64) {
    let chats = repository();
    let root = chats.path().to_path_buf();
    git(&root, &["branch", "-M", "main"]);
    git(&root, &["branch", "other"]);
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15 ^ (seed + 1));
    let mut all = Vec::new();
    for nth in 0..TURNS {
        for _ in 0..dice.roll(3) {
            touch_something(&root, &mut dice);
        }
        let turn = name("chat", &format!("turn-{nth}"));
        let (before, said) = (without_ignored(files_in(&root)), what_git_says(&root));
        chats.starts(&turn, true).await;
        assert_eq!(
            without_ignored(files_in(&root)),
            before,
            "seed {seed}: a start moves no file"
        );
        assert_eq!(
            what_git_says(&root),
            said,
            "seed {seed}: a start is not seen"
        );
        for _ in 0..dice.roll(7) {
            touch_something(&root, &mut dice);
        }
        let (after, said) = (without_ignored(files_in(&root)), what_git_says(&root));
        chats.ends(&turn, &[]);
        let kept = chats.kept("chat").await;
        assert_eq!(kept.len(), nth + 1, "seed {seed}");
        assert_eq!(
            without_ignored(files_in(&root)),
            after,
            "seed {seed}: an end moves no file"
        );
        assert_eq!(
            what_git_says(&root),
            said,
            "seed {seed}: an end is not seen"
        );
        let told = Told {
            turn,
            before,
            after,
        };
        holds(&chats, &told, seed).await;
        all.push(told);
    }
    git(&root, &["gc", "-q", "--prune=now"]);
    for told in &all {
        holds(&chats, told, seed).await;
    }
}

#[tokio::test]
async fn spec_turnkeep_001_a_storm_of_edits_is_told_exactly() {
    for seed in 0..SEEDS {
        storm(seed).await;
    }
}

fn ignored_now(root: &Path, files: &Files) -> BTreeSet<String> {
    let ignored = git(root, &["ls-files", "-oi", "--exclude-standard", "-z"]);
    let ignored = ignored.split('\0').map(str::to_owned);
    ignored.filter(|name| files.contains_key(name)).collect()
}

async fn storm_of_ignoring(seed: u64) {
    let chats = repository();
    let root = chats.path().to_path_buf();
    git(&root, &["branch", "-M", "main"]);
    git(&root, &["branch", "other"]);
    let mut dice = Dice(0xD1B5_4A32_D192_ED03 ^ (seed + 1));
    let rules = ["*.log\n", "", "*.log\ndeep/\n", "b.txt\n", "*\n"];
    for nth in 0..TURNS {
        let turn = name("chat", &format!("turn-{nth}"));
        let before = files_in(&root);
        let hidden_before = ignored_now(&root, &before);
        chats.starts(&turn, true).await;
        for _ in 0..1 + dice.roll(6) {
            match dice.roll(4) {
                0 => write(&root, ".gitignore", rules[dice.roll(5)].as_bytes()),
                1 => tries(&root, &["add", "-f", "--", dice.name()]),
                _ => touch_something(&root, &mut dice),
            }
        }
        let after = files_in(&root);
        let hidden_after = ignored_now(&root, &after);
        chats.ends(&turn, &[]);
        let at = format!("seed {seed}, turn-{nth}");
        let ready = chats.ready(&turn).await;
        let mut seen = BTreeSet::new();
        for file in ready.listing.files() {
            let path = file.path.as_str();
            let old = file.old_path.as_ref().map_or(path, |old| old.as_str());
            seen.extend([path.to_owned(), old.to_owned()]);
            if let Some(kept) = &file.old_blob {
                let was = &before[old].1;
                assert_eq!(kept, &blob_id(ObjectFormat::Sha1, was), "{at}: {old}");
            } else {
                assert!(!before.contains_key(path), "{at}: {path} is told as new");
            }
            if let Some(kept) = file.new_blob() {
                let is = &after[path].1;
                assert_eq!(kept, &blob_id(ObjectFormat::Sha1, is), "{at}: {path}");
            } else {
                assert!(!after.contains_key(path), "{at}: {path} is told as gone");
            }
        }
        for path in differ(&before, &after) {
            let is_plain = !hidden_before.contains(&path) && !hidden_after.contains(&path);
            let within = format!("{path}/");
            let was_hidden = hidden_before.iter().any(|name| name.starts_with(&within));
            if is_plain && was_hidden {
                let is_whole = ready.turn.as_ref().unwrap().is_whole;
                assert!(seen.contains(&path) || !is_whole, "{at}: {path:?} unsaid");
            } else if is_plain && !path.contains('\\') {
                assert!(seen.contains(&path), "{at}: {path:?} is missing");
            }
        }
    }
}

#[tokio::test]
async fn spec_turnkeep_003_a_storm_of_ignoring_tells_nothing_untrue() {
    for seed in 0..SEEDS {
        storm_of_ignoring(seed).await;
    }
}

struct Open {
    turn: TurnName,
    before: Files,
    wrote: BTreeSet<String>,
}

async fn storm_of_two(seed: u64) {
    let chats = repository();
    let root = chats.path().to_path_buf();
    let mut dice = Dice(0xA076_1D64_78BD_642F ^ (seed + 1));
    let (mut open, mut told): ([Option<Open>; 2], Vec<(Open, Files)>) = ([None, None], vec![]);
    let (mut nth, files) = (0, ["a.txt", "b.txt", "c.txt", "d/e.txt", "d/f.txt"]);
    for _ in 0..60 {
        let who = dice.roll(2);
        match dice.roll(4) {
            0 if open[who].is_none() => {
                nth += 1;
                let turn = name(["ours", "theirs"][who], &format!("turn-{nth}"));
                let (before, wrote) = (files_in(&root), BTreeSet::new());
                chats.starts(&turn, false).await;
                open[who] = Some(Open {
                    turn,
                    before,
                    wrote,
                });
            }
            1 if open[who].is_some() => {
                let open = open[who].take().unwrap();
                let wrote: Vec<&str> = open.wrote.iter().map(String::as_str).collect();
                let after = files_in(&root);
                chats.ends(&open.turn, &wrote);
                chats.kept(open.turn.chat()).await;
                told.push((open, after));
            }
            _ => {
                let path = files[dice.roll(files.len())];
                if let Some(open) = &mut open[who] {
                    open.wrote.insert(path.into());
                }
                let text = format!("{}\n{}\n", dice.roll(4), dice.roll(4));
                write(&root, path, text.as_bytes());
            }
        }
    }
    for (open, after) in &told {
        let at = format!("seed {seed}, {}", open.turn.turn());
        let ready = chats.ready(&open.turn).await;
        let changed = differ(&open.before, after);
        let (mine, others): (BTreeSet<_>, BTreeSet<_>) = changed
            .into_iter()
            .partition(|path| open.wrote.contains(path));
        let seen = ready.listing.files().iter();
        let seen: BTreeSet<String> = seen.map(|file| file.path.as_str().into()).collect();
        assert_eq!(seen, mine, "{at}: its own");
        for file in ready.listing.files() {
            let is = &after[file.path.as_str()].1;
            let kept = file.new_blob().cloned();
            assert_eq!(kept, Some(blob_id(ObjectFormat::Sha1, is)), "{at}");
        }
        let apart = &ready.turn.as_ref().unwrap().others;
        let apart: BTreeSet<String> = apart.iter().map(|each| each.path.as_str().into()).collect();
        assert_eq!(apart, others, "{at}: the others'");
    }
}

#[tokio::test]
async fn spec_turnkeep_004_a_storm_of_two_chats_keeps_them_apart() {
    for seed in 0..SEEDS {
        storm_of_two(seed).await;
    }
}
