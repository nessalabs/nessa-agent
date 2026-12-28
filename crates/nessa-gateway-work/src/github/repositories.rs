use async_trait::async_trait;
use nessa_contract_work::methods::GithubListRepositories;
use nessa_contract_work::methods::GithubListRepositoriesError;
use nessa_contract_work::shapes::{GithubListRepositoriesResult, GithubRepository};
use nessa_gateway_frame::{fit, Caller, Handle, Refused};
use nessa_github::domain::GithubUserRead;
use nessa_product_values::NoParams;
use nessa_protocol::protocol::LISTED_ROOM_BYTES;

use super::area::{Desk, Github};
use super::refusals::unread;

const MOST: usize = 1000;

#[async_trait]
impl Handle<GithubListRepositories> for Desk {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<GithubListRepositoriesResult, Refused<GithubListRepositoriesError>> {
        let (github, unlock) = self.open()?;
        let listed = repositories(github).await;
        self.read_within(unlock, listed)
    }
}

async fn repositories(
    github: &Github,
) -> Result<GithubListRepositoriesResult, Refused<GithubListRepositoriesError>> {
    let read = |read| github.connections.read_user(read);
    let installations = match read(GithubUserRead::Installations).await {
        Ok(value) => value,
        Err(error) => return Err(unread(error)),
    };
    let Some(listed) = installations["installations"].as_array() else {
        return Err(Refused::Because(
            GithubListRepositoriesError::GithubUnreachable,
        ));
    };
    let mut complete = installations["total_count"].as_u64() == Some(listed.len() as u64);
    let mut repositories: Vec<GithubRepository> = Vec::new();
    'installations: for installation in listed {
        if !installation["suspended_at"].is_null() {
            continue;
        }
        let Some(id) = installation["id"].as_u64() else {
            return Err(Refused::Because(
                GithubListRepositoriesError::GithubUnreachable,
            ));
        };
        for page in 1..=10 {
            let answer = match read(GithubUserRead::InstallationRepositories {
                installation: id,
                page,
            })
            .await
            {
                Ok(value) => value,
                Err(error) => return Err(unread(error)),
            };
            let Some(found) = answer["repositories"].as_array() else {
                return Err(Refused::Because(
                    GithubListRepositoriesError::GithubUnreachable,
                ));
            };
            for repository in found {
                let (Some(id), Some(full_name)) =
                    (repository["id"].as_u64(), repository["full_name"].as_str())
                else {
                    continue;
                };
                if repositories.iter().any(|known| known.id == id) {
                    continue;
                }
                if repositories.len() == MOST {
                    complete = false;
                    break 'installations;
                }
                repositories.push(GithubRepository {
                    id,
                    full_name: full_name.to_owned(),
                    private: repository["private"].as_bool().unwrap_or(false),
                    archived: repository["archived"].as_bool().unwrap_or(false),
                });
            }
            if found.len() < 100 {
                break;
            }
            if page == 10 {
                complete = false;
            }
        }
    }
    repositories.sort_by_key(|repository| repository.full_name.to_lowercase());
    let install_url = github.install_url.clone();
    let room = LISTED_ROOM_BYTES.saturating_sub(install_url.len());
    let (repositories, all_fit) = fit(repositories, MOST, room);
    Ok(GithubListRepositoriesResult {
        items: repositories,
        complete: complete && all_fit,
        install_url,
    })
}
