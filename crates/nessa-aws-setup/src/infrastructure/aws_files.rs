use super::aws_door::{is_role, is_session};
use crate::application::{CenterGrant, ConsoleGrant, Picked, ProfileStore};
use crate::domain::{
    center_session, center_sessions, free_name, is_account, is_region, plain_name, profiles,
    with_section, Profile, SignedIn,
};
use async_trait::async_trait;
use serde_json::Value;
use sha1::Digest as _;
use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use tokio::sync::{Mutex, MutexGuard};

const LINKS_FOLLOWED: usize = 16;

pub struct AwsFiles {
    config: PathBuf,
    credentials: PathBuf,
    center_cache: PathBuf,
    console_cache: PathBuf,
    writing: Mutex<()>,
    renewing: Mutex<BTreeMap<PathBuf, Unsaved>>,
}

struct Unsaved {
    spent: Value,
    renewed: Value,
}

pub(super) struct Renewing<'a> {
    files: &'a AwsFiles,
    unsaved: MutexGuard<'a, BTreeMap<PathBuf, Unsaved>>,
}

impl Renewing<'_> {
    pub(super) async fn cached(&mut self, signed_in: &SignedIn) -> Option<Value> {
        let path = self.files.cache(signed_in);
        let held: Option<Value> = serde_json::from_str(&text(&path).await).ok();
        let unsaved = self.unsaved.remove(&path);
        match unsaved.filter(|unsaved| held.as_ref() == Some(&unsaved.spent)) {
            Some(Unsaved { spent, renewed }) => {
                self.keep_renewed(signed_in, spent, renewed.clone()).await;
                Some(renewed)
            }
            None => held,
        }
    }

    pub(super) async fn keep_renewed(
        &mut self,
        signed_in: &SignedIn,
        spent: Value,
        renewed: Value,
    ) {
        let path = self.files.cache(signed_in);
        let spent = match self.unsaved.remove(&path) {
            Some(unsaved) if unsaved.renewed == spent => unsaved.spent,
            _ => spent,
        };
        if let Err(problem) = self.keep(signed_in, &renewed.to_string()).await {
            tracing::error!(problem, "a renewed AWS sign-in was not saved");
            self.unsaved.insert(path, Unsaved { spent, renewed });
        }
    }

    async fn keep(&self, signed_in: &SignedIn, cache: &str) -> Result<(), String> {
        let path = self.files.cache(signed_in);
        let cache = cache.to_owned();
        blocking(move || replace(&path, &cache, Permits::OnlyOwner)).await
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Permits {
    OnlyOwner,
    AsBefore,
}

fn told(error: &std::io::Error) -> String {
    format!("the AWS files could not be written: {}", error.kind())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn private_folder(folder: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}

fn followed(path: &Path) -> PathBuf {
    let mut path = path.to_owned();
    for _ in 0..LINKS_FOLLOWED {
        let Ok(to) = std::fs::read_link(&path) else {
            break;
        };
        path = path.parent().unwrap_or_else(|| Path::new(".")).join(to);
    }
    path
}

fn replace(path: &Path, text: &str, permits: Permits) -> std::io::Result<()> {
    let path = followed(path);
    let folder = path.parent().unwrap_or_else(|| Path::new("."));
    private_folder(folder)?;
    let held = std::fs::metadata(&path)
        .ok()
        .filter(|_| permits == Permits::AsBefore);
    let mut random = [0u8; 8];
    getrandom::fill(&mut random).map_err(|error| std::io::Error::other(error.to_string()))?;
    let beside = folder.join(format!(".nessa-{}", hex(&random)));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let written = (|| {
        let mut file = options.open(&beside)?;
        file.write_all(text.as_bytes())?;
        if let Some(held) = held {
            file.set_permissions(held.permissions())?;
        }
        file.sync_all()?;
        std::fs::rename(&beside, &path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&beside);
    }
    written
}

fn existing(path: &Path) -> std::io::Result<String> {
    match std::fs::read_to_string(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        read => read,
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> std::io::Result<T> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| "writing the AWS files stopped".to_owned())?
        .map_err(|error| told(&error))
}

async fn text(path: &PathBuf) -> String {
    tokio::fs::read_to_string(path).await.unwrap_or_default()
}

impl AwsFiles {
    pub fn new(
        config: PathBuf,
        credentials: PathBuf,
        center_cache: PathBuf,
        console_cache: PathBuf,
    ) -> Self {
        Self {
            config,
            credentials,
            center_cache,
            console_cache,
            writing: Mutex::new(()),
            renewing: Mutex::new(BTreeMap::new()),
        }
    }

    pub fn in_folder(folder: &Path) -> Self {
        Self::new(
            folder.join("config"),
            folder.join("credentials"),
            folder.join("sso").join("cache"),
            folder.join("login").join("cache"),
        )
    }

    pub fn credentials(&self) -> &Path {
        &self.credentials
    }

    pub async fn listed(&self) -> Vec<Profile> {
        profiles(&text(&self.config).await, &text(&self.credentials).await)
    }

    pub(super) async fn renewing(&self) -> Renewing<'_> {
        Renewing {
            files: self,
            unsaved: self.renewing.lock().await,
        }
    }

    fn cache(&self, signed_in: &SignedIn) -> PathBuf {
        let (folder, name) = match signed_in {
            SignedIn::Console { session } => (
                &self.console_cache,
                hex(&sha2::Sha256::digest(session.as_bytes())),
            ),
            SignedIn::IdentityCenter {
                session, start_url, ..
            } => (
                &self.center_cache,
                hex(&sha1::Sha1::digest(
                    session.as_ref().unwrap_or(start_url).as_bytes(),
                )),
            ),
        };
        folder.join(format!("{name}.json"))
    }

    async fn rewrite(
        &self,
        change: impl FnOnce(&str) -> Result<String, String> + Send + 'static,
    ) -> Result<(), String> {
        let config = self.config.clone();
        blocking(move || {
            let held = existing(&config)?;
            let written = change(&held).map_err(std::io::Error::other)?;
            if written == held {
                return Ok(());
            }
            replace(&config, &written, Permits::AsBefore)
        })
        .await
    }

    async fn write_profile(
        &self,
        known: Vec<Profile>,
        signed_in: SignedIn,
        wanted: &str,
        region: Option<&str>,
    ) -> Result<String, String> {
        let same = known.iter().find(|profile| {
            profile
                .signed_in
                .as_ref()
                .is_some_and(|held| held.same_access(&signed_in))
        });
        let name = match same {
            Some(profile) => profile.name.clone(),
            None => free_name(wanted, |name| {
                known.iter().any(|profile| profile.name == name)
            }),
        };
        if same.is_some_and(|profile| profile.region.is_some() || region.is_none()) {
            return Ok(name);
        }
        let is_new = same.is_none();
        let header = if name == "default" {
            name.clone()
        } else {
            format!("profile {name}")
        };
        let region = region.map(str::to_owned);
        self.rewrite(move |held| {
            let mut fields = Vec::new();
            let mut text = held.to_owned();
            if is_new {
                match &signed_in {
                    SignedIn::Console { session } => {
                        fields.push(("login_session", session.as_str()))
                    }
                    SignedIn::IdentityCenter {
                        session,
                        start_url,
                        region,
                        account,
                        role,
                    } => {
                        let session = session.as_deref().unwrap_or_default();
                        text = with_section(
                            &text,
                            &format!("sso-session {session}"),
                            &[
                                ("sso_start_url", start_url),
                                ("sso_region", region),
                                ("sso_registration_scopes", "sso:account:access"),
                            ],
                        );
                        fields.extend([
                            ("sso_session", session),
                            ("sso_account_id", account),
                            ("sso_role_name", role),
                        ]);
                    }
                }
            }
            if let Some(region) = &region {
                fields.push(("region", region));
            }
            Ok(with_section(&text, &header, &fields))
        })
        .await?;
        Ok(name)
    }
}

#[async_trait]
impl ProfileStore for AwsFiles {
    async fn profiles(&self) -> Vec<Profile> {
        self.listed().await
    }

    async fn keep_console(
        &self,
        grant: &ConsoleGrant,
        region: Option<&str>,
    ) -> Result<String, String> {
        if !(is_session(&grant.session) && region.is_none_or(is_region)) {
            return Err("AWS named a sign-in Nessa can't keep".to_owned());
        }
        let _writing = self.writing.lock().await;
        let signed_in = SignedIn::Console {
            session: grant.session.clone(),
        };
        self.renewing()
            .await
            .keep(&signed_in, grant.cache.expose())
            .await?;
        let wanted = format!("nessa-{}", signed_in.account().unwrap_or("aws"));
        let known = self.listed().await;
        self.write_profile(known, signed_in, &wanted, region).await
    }

    async fn keep_center(&self, grant: &CenterGrant, picked: &Picked) -> Result<String, String> {
        let plain = is_account(&picked.account.id)
            && is_role(&picked.role)
            && is_region(&grant.region)
            && is_region(&picked.region);
        if !plain {
            return Err("AWS named an account or a role Nessa can't keep".to_owned());
        }
        let _writing = self.writing.lock().await;
        let config = text(&self.config).await;
        let taken = center_sessions(&config);
        let company = grant.start_url.trim_start_matches("https://");
        let company = plain_name(company.split('.').next().unwrap_or(company));
        let session = center_session(&config, &grant.start_url, &grant.region)
            .unwrap_or_else(|| free_name(&company, |name| taken.iter().any(|held| held == name)));
        let known = self.listed().await;
        let wanted = format!(
            "{}-{}",
            plain_name(&picked.role),
            plain_name(&picked.account.name)
        );
        let mut signed_in = SignedIn::IdentityCenter {
            session: Some(session),
            start_url: grant.start_url.clone(),
            region: grant.region.clone(),
            account: picked.account.id.clone(),
            role: picked.role.clone(),
        };
        if let Some(held) = known
            .iter()
            .filter_map(|profile| profile.signed_in.as_ref())
            .find(|held| held.same_access(&signed_in))
        {
            signed_in = held.clone();
        }
        self.renewing()
            .await
            .keep(&signed_in, grant.cache.expose())
            .await?;
        self.write_profile(known, signed_in, &wanted, Some(&picked.region))
            .await
    }

    async fn renew_center(
        &self,
        grant: &CenterGrant,
        profile: &str,
        access: (&str, &str),
    ) -> Result<String, String> {
        let _writing = self.writing.lock().await;
        let known = self.listed().await;
        let signed_in = known
            .into_iter()
            .find(|known| known.name == profile)
            .and_then(|known| known.signed_in)
            .filter(|held| {
                matches!(held, SignedIn::IdentityCenter { start_url, region, account, role, .. }
                    if *start_url == grant.start_url
                        && *region == grant.region
                        && (account.as_str(), role.as_str()) == access)
            })
            .ok_or_else(|| "the profile changed while it was signing in".to_owned())?;
        self.renewing()
            .await
            .keep(&signed_in, grant.cache.expose())
            .await?;
        Ok(profile.to_owned())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;

    fn mode(path: &Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn spec_awssign_004_only_this_person_can_read_what_a_sign_in_keeps() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("sso").join("cache").join("a.json");
        replace(&file, "secret", Permits::OnlyOwner).unwrap();
        assert_eq!(mode(&file), 0o600);
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        replace(&file, "secret", Permits::OnlyOwner).unwrap();
        assert_eq!(mode(&file), 0o600);
        assert_eq!(mode(file.parent().unwrap()), 0o700);
    }

    #[tokio::test]
    async fn spec_awssign_004_a_renewal_that_could_not_be_saved_is_kept_and_saved_later() {
        let folder = tempfile::tempdir().unwrap();
        let files = AwsFiles::in_folder(folder.path());
        let signed_in = SignedIn::Console {
            session: "arn:aws:iam::000000000001:user/ada".to_owned(),
        };
        let spent = serde_json::json!({ "refreshToken": "1" });
        let renewed = serde_json::json!({ "refreshToken": "2" });
        let in_the_way = folder.path().join("login");
        std::fs::write(&in_the_way, "").unwrap();
        let between = serde_json::json!({ "refreshToken": "1b" });
        for (from, to) in [(&spent, &between), (&between, &renewed)] {
            files
                .renewing()
                .await
                .keep_renewed(&signed_in, from.clone(), to.clone())
                .await;
        }
        std::fs::remove_file(&in_the_way).unwrap();
        let path = files.cache(&signed_in);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, spent.to_string()).unwrap();
        let mut renewing = files.renewing().await;
        assert_eq!(renewing.cached(&signed_in).await, Some(renewed.clone()));
        let saved = std::fs::read_to_string(&path).unwrap();
        assert_eq!(saved, renewed.to_string());

        let newer = serde_json::json!({ "refreshToken": "3" });
        renewing
            .unsaved
            .insert(path.clone(), Unsaved { spent, renewed });
        std::fs::write(&path, newer.to_string()).unwrap();
        assert_eq!(renewing.cached(&signed_in).await, Some(newer));
    }

    #[test]
    fn spec_awssign_003_a_config_file_that_is_a_link_stays_one_and_keeps_its_permissions() {
        let folder = tempfile::tempdir().unwrap();
        let real = folder.path().join("dotfiles-config");
        std::fs::write(&real, "old").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o644)).unwrap();
        let link = folder.path().join("config");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        replace(&link, "new", Permits::AsBefore).unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "new");
        assert_eq!(mode(&real), 0o644);
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 2);
        std::fs::remove_file(&real).unwrap();
        replace(&link, "again", Permits::AsBefore).unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "again");
    }
}
