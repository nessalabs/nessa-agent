//! Search templates. Google, Bing, DuckDuckGo, and a custom template share one expander.
//!
//! Typed input stays with the address bar. This module expands a template
//! the caller has already selected.

use std::fmt;

use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};

use crate::caps::{MAX_QUERY_BYTES, MAX_TEMPLATE_BYTES};

const UNRESERVED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

fn authority_has_at(template: &str) -> bool {
    let Some((_, rest)) = template.split_once("://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    authority.contains('@')
}

const GOOGLE: &str = "https://www.google.com/search?q=%s";
const BING: &str = "https://www.bing.com/search?q=%s";
const DUCKDUCKGO: &str = "https://duckduckgo.com/?q=%s";

/// Why a search template or query was rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SearchError {
    /// The template is not an `http` or `https` address with one `%s`.
    Template,
    /// The template carries a username or password.
    Userinfo,
    /// The query is longer than its cap.
    Query,
}

impl fmt::Display for SearchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Template => "search template",
            Self::Userinfo => "search template userinfo",
            Self::Query => "search query",
        })
    }
}

impl std::error::Error for SearchError {}

/// An `http` or `https` template with one `%s` placeholder.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SearchTemplate {
    template: String,
}

impl SearchTemplate {
    /// Parse a template. `%s` is the one placeholder, not a percent-escape.
    pub fn parse(template: &str) -> Result<Self, SearchError> {
        if template.len() > MAX_TEMPLATE_BYTES || template.matches("%s").count() != 1 {
            return Err(SearchError::Template);
        }
        if authority_has_at(template) {
            return Err(SearchError::Userinfo);
        }
        let probe = template.replacen("%s", "q", 1);
        let url = url::Url::parse(&probe).map_err(|_| SearchError::Template)?;
        if url.scheme() != "http" && url.scheme() != "https" {
            return Err(SearchError::Template);
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(SearchError::Userinfo);
        }
        if url.host_str().is_none() {
            return Err(SearchError::Template);
        }
        Ok(Self {
            template: template.to_string(),
        })
    }

    /// Substitute `query`, percent-encoded, for the placeholder.
    pub fn expand(&self, query: &str) -> Result<String, SearchError> {
        if query.len() > MAX_QUERY_BYTES {
            return Err(SearchError::Query);
        }
        let encoded = utf8_percent_encode(query, UNRESERVED).to_string();
        let expanded = self.template.replacen("%s", &encoded, 1);
        let url = url::Url::parse(&expanded).map_err(|_| SearchError::Template)?;
        if url.scheme() != "http" && url.scheme() != "https" {
            return Err(SearchError::Template);
        }
        Ok(url.to_string())
    }

    /// The template, including its `%s`.
    pub fn as_str(&self) -> &str {
        &self.template
    }
}

/// A search engine the caller has selected.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SearchEngine {
    /// Google.
    Google,
    /// Bing.
    Bing,
    /// DuckDuckGo.
    DuckDuckGo,
    /// A template the person supplied.
    Custom(SearchTemplate),
}

impl SearchEngine {
    /// The template this engine expands.
    pub fn template(&self) -> SearchTemplate {
        match self {
            Self::Google => SearchTemplate::parse(GOOGLE).expect("google template"),
            Self::Bing => SearchTemplate::parse(BING).expect("bing template"),
            Self::DuckDuckGo => SearchTemplate::parse(DUCKDUCKGO).expect("duckduckgo template"),
            Self::Custom(template) => template.clone(),
        }
    }

    /// The search address for `query`.
    pub fn search_url(&self, query: &str) -> Result<String, SearchError> {
        self.template().expand(query)
    }
}

/// The selected search engine.
pub trait SearchEngineConfig: Send {
    /// The engine currently selected.
    fn engine(&self) -> SearchEngine;

    /// Choose `engine`.
    fn select(&mut self, engine: SearchEngine);

    /// Expand the selected engine.
    fn search_url(&self, query: &str) -> Result<String, SearchError> {
        self.engine().search_url(query)
    }
}

/// In-memory search selection. It starts on Google.
#[cfg(any(test, feature = "test-doubles"))]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FakeSearchEngines {
    engine: SearchEngine,
}

#[cfg(any(test, feature = "test-doubles"))]
impl Default for FakeSearchEngines {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(any(test, feature = "test-doubles"))]
impl FakeSearchEngines {
    /// Google.
    pub fn new() -> Self {
        Self {
            engine: SearchEngine::Google,
        }
    }
}

#[cfg(any(test, feature = "test-doubles"))]
impl SearchEngineConfig for FakeSearchEngines {
    fn engine(&self) -> SearchEngine {
        self.engine.clone()
    }

    fn select(&mut self, engine: SearchEngine) {
        self.engine = engine;
    }
}
