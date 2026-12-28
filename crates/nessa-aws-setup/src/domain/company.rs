use regex::Regex;

struct Spelling {
    pattern: &'static str,
    longest: usize,
}

include!(concat!(env!("OUT_DIR"), "/company_sign_in.rs"));

impl Spelling {
    fn takes(&self, text: &str) -> bool {
        text.len() <= self.longest
            && Regex::new(&format!("^(?:{})$", self.pattern))
                .expect("the published pattern compiles")
                .is_match(text)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MisspeltSignIn {
    Issuer,
    ClientId,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompanySignIn {
    issuer: String,
    client_id: String,
}

impl CompanySignIn {
    pub fn new(issuer: &str, client_id: &str) -> Result<Self, MisspeltSignIn> {
        if !ISSUER.takes(issuer) {
            return Err(MisspeltSignIn::Issuer);
        }
        if !CLIENT_ID.takes(client_id) {
            return Err(MisspeltSignIn::ClientId);
        }
        Ok(Self {
            issuer: issuer.to_owned(),
            client_id: client_id.to_owned(),
        })
    }

    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    pub fn as_the_provider_spells(&self, issuer: &str) -> Result<Self, MisspeltSignIn> {
        Self::new(issuer, &self.client_id)
    }

    pub fn is_the_same_place(&self, other: &Self) -> bool {
        self.issuer.trim_end_matches('/') == other.issuer.trim_end_matches('/')
    }
}
