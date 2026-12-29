use nessa_bookmarks_core::{Holds, Limits, Tree};
use url::Url;

pub const MAX_BOOKMARKS: usize = 1_000;
pub const MAX_FOLDERS: usize = 200;
pub const MAX_ITEMS: usize = MAX_BOOKMARKS + MAX_FOLDERS;
pub const MAX_FOLDERS_DEEP: usize = 8;
pub const MAX_STEPS: usize = 100;
pub const MAX_ID_CHARACTERS: usize = 64;
pub const MAX_NAME_CHARACTERS: usize = 200;
pub const MAX_ADDRESS_CHARACTERS: usize = 2_048;

pub const LIMITS: Limits = Limits {
    bookmarks: MAX_BOOKMARKS,
    folders: MAX_FOLDERS,
    deep: MAX_FOLDERS_DEEP,
};

pub type Bookmarks = Tree<ItemId, Item>;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Owner {
    pub organization: String,
    pub person: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ItemId(String);

impl ItemId {
    pub fn new(id: String) -> Option<Self> {
        let fits = (1..=MAX_ID_CHARACTERS).contains(&id.len())
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
        fits.then_some(Self(id))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    Name,
    Address,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Item {
    name: String,
    url: Option<String>,
}

impl Item {
    pub fn folder(name: &str) -> Result<Self, Unfit> {
        let name = plain(name)?.ok_or(Unfit::Name)?;
        Ok(Self { name, url: None })
    }

    pub fn page(name: &str, address: &str) -> Result<Self, Unfit> {
        let url = Url::parse(address).map_err(|_| Unfit::Address)?;
        let signed_in = !url.username().is_empty() || url.password().is_some();
        let web = matches!(url.scheme(), "http" | "https") && !signed_in;
        let host = url.host_str().filter(|_| web);
        let host = host.ok_or(Unfit::Address)?.to_owned();
        let address = String::from(url);
        if address.chars().count() > MAX_ADDRESS_CHARACTERS {
            return Err(Unfit::Address);
        }
        let name = match plain(name)? {
            Some(name) => name,
            None => host.chars().take(MAX_NAME_CHARACTERS).collect(),
        };
        Ok(Self {
            name,
            url: Some(address),
        })
    }

    pub fn renamed(&self, name: &str) -> Result<Self, Unfit> {
        let name = plain(name)?.ok_or(Unfit::Name)?;
        let url = self.url.clone();
        Ok(Self { name, url })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }
}

impl Holds for Item {
    fn is_folder(&self) -> bool {
        self.url.is_none()
    }
}

fn plain(name: &str) -> Result<Option<String>, Unfit> {
    let spaced = name.replace(char::is_control, " ");
    let name = spaced.trim();
    if name.chars().count() > MAX_NAME_CHARACTERS {
        return Err(Unfit::Name);
    }
    Ok((!name.is_empty()).then(|| name.to_owned()))
}
