use super::ports::{Asked, ChangeProblem, Done, Elsewhere, Lying, NotRead, Page, StoreProblem};
use super::service::{adding, said, By, Definitions, New};
use crate::domain::{
    brought, Brought, DefinitionId, Files, Invalid, Origin, Owner, Place, Reported, SkillRef,
    Source, Versions, Why,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    New,
    Changed,
    Same,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Usable {
    pub id: DefinitionId,
    pub description: String,
    pub standing: Standing,
    pub latest: u32,
    pub archived: bool,
    pub report: Vec<Reported>,
    pub needs: Vec<SkillRef>,
    pub left_out: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub place: Place,
    pub origin: Option<Origin>,
    pub read: Result<Usable, Invalid>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundPage {
    pub page: Page<Found>,
    pub unread: Vec<Source>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddFound {
    pub place: Place,
    pub note: String,
    pub seen_latest: u32,
}

fn taken(place: &Place, lying: Lying) -> Result<(Brought, usize), Invalid> {
    let files = Files::new(lying.files)?;
    Ok((brought(place, files)?, lying.left_out))
}

impl Definitions {
    pub async fn found(
        &self,
        owner: &Owner,
        elsewhere: &dyn Elsewhere,
        after: Option<&Place>,
        most: usize,
    ) -> Result<FoundPage, StoreProblem> {
        let mut places = elsewhere.places().await;
        places.found.sort();
        let later = |place: &Place| after.is_none_or(|after| place > after);
        let mut rows = Vec::new();
        let mut more = false;
        for place in places.found.into_iter().filter(later) {
            if rows.len() == most {
                more = true;
                break;
            }
            let read = match elsewhere.read(&place).await {
                Err(NotRead::Gone) => continue,
                Err(NotRead::Unreadable) => Err(Invalid::file(&place.path, Why::Unreadable)),
                Err(NotRead::TooMuch) => Err(Invalid::file(&place.path, Why::TooMany)),
                Ok(lying) => match taken(&place, lying) {
                    Err(why) => Err(why),
                    Ok((brought, left_out)) => Ok(self.compared(owner, brought, left_out).await?),
                },
            };
            let origin = places.origins.remove(&place);
            rows.push(Found {
                place,
                origin,
                read,
            });
        }
        Ok(FoundPage {
            page: Page { rows, more },
            unread: places.unread,
        })
    }

    async fn compared(
        &self,
        owner: &Owner,
        brought: Brought,
        left_out: usize,
    ) -> Result<Usable, StoreProblem> {
        let kept = self.store().one(owner, &brought.id).await?;
        let digest = brought.files.digest();
        let latest = kept.map_or(0, Versions::latest);
        let archived = kept.is_some_and(Versions::archived);
        let standing = if latest == 0 {
            Standing::New
        } else if self.store().has_files(owner, &brought.id, &digest).await? {
            Standing::Same
        } else {
            Standing::Changed
        };
        Ok(Usable {
            needs: self.not_kept(owner, &brought.skills).await?,
            id: brought.id,
            description: brought.description,
            standing,
            latest,
            archived,
            report: brought.report,
            left_out,
        })
    }

    pub async fn add_found(
        &self,
        owner: &Owner,
        elsewhere: &dyn Elsewhere,
        id: &DefinitionId,
        by: &By,
        asked: AddFound,
    ) -> Result<Done, ChangeProblem> {
        let AddFound {
            place,
            note,
            seen_latest,
        } = asked;
        let asked = said(&[&place.written(), &note, &seen_latest.to_string()]);
        let new = self.lying_there(owner, elsewhere, id, &place, note).await;
        let new = match new {
            Err(ChangeProblem::Unavailable(why)) => return Err(ChangeProblem::Unavailable(why)),
            Err(why) => Err(why),
            Ok(new) => new,
        };
        let decides = adding(new, seen_latest);
        self.store()
            .change(owner, id, by, Asked::AddFound(place), asked, decides)
            .await
    }

    async fn lying_there(
        &self,
        owner: &Owner,
        elsewhere: &dyn Elsewhere,
        id: &DefinitionId,
        place: &Place,
        note: String,
    ) -> Result<New, ChangeProblem> {
        let lying = elsewhere.read(place).await.map_err(|why| match why {
            NotRead::Gone => ChangeProblem::NotFound,
            NotRead::Unreadable => {
                ChangeProblem::Invalid(Invalid::file(&place.path, Why::Unreadable))
            }
            NotRead::TooMuch => ChangeProblem::Invalid(Invalid::file(&place.path, Why::TooMany)),
        })?;
        let (brought, _) = taken(place, lying).map_err(ChangeProblem::Invalid)?;
        if brought.id != *id {
            let file = id.kind.file();
            let other = Invalid::field(file, "name", Why::OtherName);
            return Err(ChangeProblem::Invalid(other));
        }
        self.new_version(owner, id, brought.files, note).await
    }
}
