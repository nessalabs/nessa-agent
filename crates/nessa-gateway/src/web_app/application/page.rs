use base64::{engine::general_purpose::STANDARD, Engine};
use sha2::{Digest, Sha256};

/// The window's page and the content policy it is served under. Its inline
/// scripts are allowed by their SHA-256 hashes, read from the page itself,
/// so the policy names exactly the scripts the build put there.
pub struct Page {
    html: Vec<u8>,
    script_hashes: Vec<String>,
}

impl Page {
    pub fn new(html: Vec<u8>) -> Option<Self> {
        let text = std::str::from_utf8(&html).ok()?;
        let script_hashes = inline_scripts(text)?
            .into_iter()
            .map(|script| format!("'sha256-{}'", STANDARD.encode(Sha256::digest(script))))
            .collect();
        Some(Self {
            html,
            script_hashes,
        })
    }

    pub fn html(&self) -> &[u8] {
        &self.html
    }

    /// The content policy for the page served at `host`, a loopback authority
    /// the request named, so the page's socket back to it is allowed.
    /// `providers` are the origins of the identity provider a hosted gateway
    /// signs people in with, which the page calls for discovery and the code
    /// exchange (any https origin is allowed already; a provider on this
    /// machine is named here).
    pub fn content_policy(&self, host: &str, providers: &[String]) -> String {
        let scripts = self.script_hashes.join(" ");
        let providers: String = providers
            .iter()
            .map(|origin| format!(" {origin}"))
            .collect();
        format!(
            "default-src 'self'; script-src 'self' 'wasm-unsafe-eval' {scripts}; \
             style-src 'self' 'unsafe-inline'; font-src 'self' data:; \
             media-src 'self' data: blob:; img-src 'self' blob: data: https:; \
             connect-src 'self' ws://{host} blob: https:{providers}; worker-src 'self' blob:; \
             object-src 'none'; base-uri 'self'; form-action 'none'; frame-ancestors 'none'"
        )
    }
}

fn inline_scripts(html: &str) -> Option<Vec<&str>> {
    let mut scripts = Vec::new();
    let mut rest = html;
    while let Some(start) = rest.find("<script") {
        let tag_end = start + rest[start..].find('>')?;
        let tag = &rest[start..tag_end];
        let body_start = tag_end + 1;
        let body_end = body_start + rest[body_start..].find("</script>")?;
        if !tag.contains(" src=") {
            scripts.push(&rest[body_start..body_end]);
        }
        rest = &rest[body_end + "</script>".len()..];
    }
    Some(scripts)
}

#[cfg(test)]
#[path = "../../../tests/web_app/page.rs"]
mod tests;
