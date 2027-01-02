use super::{place_in, words, GitWorktrees};
use crate::{
    application::FoundServer,
    domain::{AwayError, ServerCopy, WhyMissing},
};
use nessa_databases_core::{
    database_it_is_beside, ending_of, is_env, is_named_as_sqlite, server_databases,
    with_files_elsewhere, with_own_server_databases, Known, ServerDatabase, BESIDE_SQLITE,
    LETTERS_OF_A_WORKTREE, SQLITE_START,
};
use nessa_databases_talk::Secret;
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    ffi::OsString,
    fs::{self, File, OpenOptions, Permissions},
    io::{ErrorKind, Read, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::{OpenOptionsExt, PermissionsExt},
    },
    path::{Component, Path, PathBuf},
};

const OWNER_ONLY: u32 = 0o600;
const MOST_BYTES_OF_AN_ENV_FILE: u64 = 1024 * 1024;

impl GitWorktrees {
    async fn nobodys_work(
        &self,
        folder: &Path,
        paths: impl Iterator<Item = &str>,
    ) -> Result<Vec<String>, AwayError> {
        let beside: Vec<_> = paths
            .filter(|path| !path.contains(char::REPLACEMENT_CHARACTER))
            .filter_map(|path| Some((path, database_it_is_beside(path)?.to_owned())))
            .collect();
        if beside.is_empty() {
            return Ok(Vec::new());
        }
        let databases: Vec<_> = beside.iter().map(|(_, path)| path.clone()).collect();
        let ignored = self.ignored(folder, &databases, &[]).await?;
        let of_ignored = beside.iter().filter(|(_, path)| ignored.contains(path));
        Ok(of_ignored.map(|(path, _)| (*path).to_owned()).collect())
    }

    async fn staged_and_nobodys(
        &self,
        folder: &Path,
        index: Option<&Path>,
    ) -> Result<Vec<String>, AwayError> {
        let new = ["diff", "--cached", "--no-renames", "--name-only"];
        let mut new = words(new);
        new.extend(words(["--diff-filter=A", "-z", "HEAD", "--"]));
        new.extend(beside_any());
        let new = self.run(folder, index, new).await?;
        self.nobodys_work(folder, new.split('\0')).await
    }

    pub(super) async fn unstages(
        &self,
        folder: &Path,
        index: Option<&Path>,
    ) -> Result<(), AwayError> {
        let staged = self.staged_and_nobodys(folder, index).await?;
        if staged.is_empty() {
            return Ok(());
        }
        let mut leaves = words(["rm", "--cached", "--quiet", "--force", "--"]);
        leaves.extend(
            staged
                .iter()
                .map(|path| format!(":(top,literal){path}").into()),
        );
        self.run(folder, index, leaves).await.map(|_| ())
    }

    pub(super) async fn what_does_not_count(
        &self,
        folder: &Path,
    ) -> Result<Vec<String>, AwayError> {
        let mut listed = words(["ls-files", "--others", "--exclude-standard", "-z", "--"]);
        listed.extend(beside_any());
        let there = self.run(folder, None, listed).await?;
        let mut all = self.nobodys_work(folder, there.split('\0')).await?;
        all.extend(self.staged_and_nobodys(folder, None).await?);
        Ok(all)
    }

    pub(super) async fn committed_env_files(
        &self,
        folder: &Path,
    ) -> Result<Vec<String>, AwayError> {
        let listed = words(["ls-files", "-z", "--", ":(top,glob)**/.env*"]);
        let listed = self.run(folder, None, listed).await?;
        let named = listed.split('\0').filter(|path| is_env_file(path));
        Ok(named.map(str::to_owned).collect())
    }

    pub(super) async fn has_open(&self, folder: &Path) -> Result<bool, AwayError> {
        let open = ["status", "--porcelain", "-z", "--ignore-submodules=none"];
        let open = self.run(folder, None, words(open)).await?;
        let open: Vec<_> = open.split('\0').filter(|line| !line.is_empty()).collect();
        let is_new = |line: &&&str| line.starts_with("??") || line.starts_with('A');
        let new = open.iter().filter(is_new).filter_map(|line| line.get(3..));
        Ok(self.nobodys_work(folder, new).await?.len() < open.len())
    }

    pub(super) async fn adds_all(
        &self,
        folder: &Path,
        index: Option<&Path>,
    ) -> Result<(), AwayError> {
        let mut adds = words(["add", "--all", "--", ":/"]);
        adds.extend(without(&self.what_does_not_count(folder).await?));
        self.run(folder, index, adds).await?;
        self.unstages(folder, index).await
    }
}

fn beside_any() -> impl Iterator<Item = OsString> {
    let any = |ending| format!(":(top,glob)**/*{ending}").into();
    BESIDE_SQLITE.into_iter().map(any)
}

pub(super) fn without(paths: &[String]) -> impl Iterator<Item = OsString> + '_ {
    let out = |path: &String| format!(":(top,exclude,literal){path}").into();
    paths.iter().map(out)
}

pub(super) fn is_env_file(path: &str) -> bool {
    path.rsplit('/').next().is_some_and(is_env)
}

pub(super) fn put_secret(
    project: &Path,
    folder: &Path,
    lands: &Path,
    (path, secrets): (&str, &[String]),
) -> Result<(), AwayError> {
    let from = project.join(path);
    let place = place_in(folder, path)?;
    let put = match is_env_file(path) {
        true => put_env((path, secrets), &place, (project, folder), lands),
        false => fs::copy(&from, &place).map(|_| ()),
    };
    match put {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(AwayError::Files(format!("{path}: {error}")))
        }
        _ => Ok(()),
    }
}

fn env_text(file: &Path) -> std::io::Result<Option<Vec<u8>>> {
    if !fs::metadata(file)?.is_file() {
        return Ok(None);
    }
    let mut text = Vec::new();
    let most = MOST_BYTES_OF_AN_ENV_FILE;
    File::open(file)?.take(most + 1).read_to_end(&mut text)?;
    Ok((text.len() as u64 <= most).then_some(text))
}

fn put_env(
    (path, secrets): (&str, &[String]),
    place: &Path,
    (project, folder): (&Path, &Path),
    lands: &Path,
) -> std::io::Result<()> {
    let from = &project.join(path);
    let text = env_text(from)?;
    let rights = fs::metadata(from)?.permissions().mode();
    let known = || known_beside(project, folder, (path, secrets));
    let named = text.and_then(|text| naming_own_places(text, &known(), project, lands));
    let Some(text) = named else {
        tracing::warn!(file = %from.display(), "a file's addresses can't name the worktree");
        return Ok(());
    };
    let mut new = OpenOptions::new();
    let new = new.write(true).create_new(true).mode(OWNER_ONLY);
    let mut new = new.open(place)?;
    let written = new
        .write_all(&text)
        .and_then(|()| new.set_permissions(Permissions::from_mode(rights)));
    written.inspect_err(|_| {
        let _ = fs::remove_file(place);
    })
}

fn naming_own_places(
    text: Vec<u8>,
    known: &Beside,
    project: &Path,
    lands: &Path,
) -> Option<Vec<u8>> {
    let projects = names_of(project);
    let own = |path: &str| {
        let path = Path::new(path);
        let within = within(path, &projects)?;
        if path.starts_with(lands) || !is_sqlite(path) {
            return None;
        }
        lands.join(within).to_str().map(str::to_owned)
    };
    let read = String::from_utf8_lossy(&text);
    let now = with_files_elsewhere(&read, &known.for_files, own)?;
    let (now, _) = with_own_server_databases(&now, &known.for_servers, &ending_for(lands)?)?;
    let is_as_it_was = now == read;
    let is_text = matches!(read, std::borrow::Cow::Borrowed(_));
    match (is_as_it_was, is_text) {
        (true, _) => Some(text),
        (false, true) => Some(now.into_bytes()),
        (false, false) => None,
    }
}

fn ending_for(lands: &Path) -> Option<String> {
    let whole = Sha256::digest(lands.as_os_str().as_bytes());
    let letters: String = whole.iter().map(|byte| format!("{byte:02x}")).collect();
    ending_of(&letters[..LETTERS_OF_A_WORKTREE])
}

pub(super) fn servers_named(
    project: &Path,
    folder: &Path,
    lands: &Path,
    (path, secrets): (&str, &[String]),
) -> Vec<FoundServer> {
    let known = known_beside(project, folder, (path, secrets));
    let named = env_text(&project.join(path))
        .ok()
        .flatten()
        .and_then(|text| {
            let ending = ending_for(lands)?;
            let text = String::from_utf8_lossy(&text);
            let (_, named) = with_own_server_databases(&text, &known.for_servers, &ending)?;
            Some((named, ending))
        });
    let (named, ending) = named.unwrap_or_default();
    let found = named.into_iter().map(|one| FoundServer {
        source: format!("{path}#{}", one.variable),
        copy: one.is_here.then(|| format!("{}{ending}", one.name)),
        host: one.host,
        port: one.port,
        name: one.name,
        address: one.address.map(Secret),
    });
    found.collect()
}

pub(super) fn names_a_server_here(
    project: &Path,
    folder: &Path,
    (path, secrets): (&str, &[String]),
) -> bool {
    let Ok(Some(text)) = env_text(&folder.join(path)) else {
        return false;
    };
    let known = known_beside(project, folder, (path, secrets));
    let named = server_databases(&String::from_utf8_lossy(&text), &known.for_servers);
    named.is_none_or(|named| named.iter().any(|one| one.is_here))
}

pub(super) fn address_of_server(copy: &ServerCopy) -> Option<Secret> {
    let (path, variable) = copy.source.rsplit_once('#')?;
    let known = known_beside(&copy.project, &copy.project, (path, &[]));
    let text = env_text(&copy.project.join(path)).ok()??;
    let all = server_databases(&String::from_utf8_lossy(&text), &known.for_servers)?;
    let is_there = |one: &ServerDatabase| {
        one.is_here && one.address.is_some() && (&one.host, &one.port) == (&copy.host, &copy.port)
    };
    let mut all: Vec<_> = all.into_iter().filter(is_there).collect();
    all.sort_by_key(|one| one.variable != variable);
    all.into_iter().next()?.address.map(Secret)
}

pub(super) fn databases_named(
    project: &Path,
    folder: &Path,
    lands: &Path,
    (path, secrets): (&str, &[String]),
) -> Vec<String> {
    let Ok(Some(text)) = env_text(&folder.join(path)) else {
        return Vec::new();
    };
    let named = RefCell::new(Vec::new());
    let own = [lands.to_owned()];
    let _ = with_files_elsewhere(
        &String::from_utf8_lossy(&text),
        &known_beside(project, folder, (path, secrets)).for_files,
        |path| {
            let within = within(Path::new(path), &own)?;
            let theirs = project.join(&within);
            if theirs.is_file() && is_sqlite(&theirs) {
                named
                    .borrow_mut()
                    .extend(within.to_str().map(str::to_owned));
            }
            None
        },
    );
    named.into_inner()
}

struct Beside {
    for_files: Known,
    for_servers: Known,
}

fn known_beside(project: &Path, folder: &Path, (path, secrets): (&str, &[String])) -> Beside {
    let home = std::env::home_dir();
    let mut known = Known::home(home.as_deref().and_then(Path::to_str));
    let within = Path::new(path).parent().unwrap_or(Path::new(""));
    let is_beside =
        |one: &&Path| one.parent() == Some(within) && one.to_str().is_some_and(is_env_file);
    let secrets: Vec<_> = secrets.iter().map(Path::new).filter(is_beside).collect();
    let there = fs::read_dir(folder.join(within)).into_iter().flatten();
    let there = there.flatten().filter_map(|entry| {
        let name = entry.file_name().into_string().ok()?;
        is_env(&name).then(|| within.join(name))
    });
    let mut there: Vec<_> = there.collect();
    there.retain(|path| !secrets.contains(&path.as_path()));
    there.sort();
    let mut read = |file: PathBuf| match env_text(&file) {
        Ok(Some(text)) => Some(String::from_utf8_lossy(&text).into_owned()),
        Ok(None) if !file.is_file() => None,
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Ok(None) | Err(_) => {
            known.knows_not_all();
            None
        }
    };
    let put = secrets.iter().filter_map(|path| read(project.join(path)));
    let mut all: Vec<_> = put.collect();
    let there: Vec<_> = there
        .iter()
        .filter_map(|path| read(folder.join(path)))
        .collect();
    known.learn_fixed(&there);
    all.extend(there);
    let mut for_servers = known.clone().with_servers();
    for_servers.learn(&all);
    known.learn(&all);
    Beside {
        for_files: known,
        for_servers,
    }
}

pub(super) fn why_left_out(
    project: &Path,
    folder: &Path,
    lands: &Path,
    (path, secrets): (&str, &[String]),
) -> WhyMissing {
    let known = known_beside(project, folder, (path, secrets));
    let text = env_text(&project.join(path)).ok().flatten();
    match text.map(|text| naming_own_places(text, &known, project, lands)) {
        Some(None) => WhyMissing::Address,
        _ => WhyMissing::Failed,
    }
}

fn within(path: &Path, folders: &[PathBuf]) -> Option<PathBuf> {
    let is_plain = |part: Component<'_>| matches!(part, Component::Normal(_));
    names_of(path).into_iter().find_map(|path| {
        folders.iter().find_map(|folder| {
            let within = path.strip_prefix(folder).ok()?;
            let is_inside = within.components().next().is_some();
            (is_inside && within.components().all(is_plain)).then(|| within.to_owned())
        })
    })
}

fn names_of(path: &Path) -> Vec<PathBuf> {
    let by_its_folder = || {
        let folder = fs::canonicalize(path.parent()?).ok()?;
        Some(folder.join(path.file_name()?))
    };
    let names = [
        Some(path.to_owned()),
        by_its_folder(),
        fs::canonicalize(path).ok(),
    ];
    names.into_iter().flatten().collect()
}

fn is_sqlite(path: &Path) -> bool {
    let starts_right = || {
        let mut start = [0; SQLITE_START.len()];
        File::open(path)
            .is_ok_and(|mut file| file.read_exact(&mut start).is_ok() && start == *SQLITE_START)
    };
    let is_one_word = |name: &str| !name.contains(char::is_whitespace);
    let name = path.file_name().and_then(|name| name.to_str());
    match path.is_file() {
        true => name.is_some_and(is_named_as_sqlite) || starts_right(),
        false => name.is_some_and(|name| is_named_as_sqlite(name) && is_one_word(name)),
    }
}
