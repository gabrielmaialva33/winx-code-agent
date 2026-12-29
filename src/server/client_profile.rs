//! Client family detection for transport-level tuning.
//!
//! Remote clients differ in ways that matter for latency and payload size
//! (per-call timeouts, which result fields reach the model). Detection uses the
//! self-reported `clientInfo.name` and, for Devin, the HTTP `User-Agent`, so it
//! only ever selects tuning, never authority: path, command, mode and principal
//! checks never consult it.

use axum::http::{header::USER_AGENT, request::Parts};
use rmcp::service::{RequestContext, RoleServer};

/// Bound for a remote-supplied value that ends up in telemetry.
const MAX_USER_AGENT_PRODUCT_BYTES: usize = 64;

/// Known MCP client families. Unknown clients get the conservative defaults.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ClientProfile {
    /// `ChatGPT` connectors and apps (`openai-mcp`).
    ChatGpt,
    /// `OpenAI` Codex (`openai-mcp (Codex)` or a `codex` client name).
    Codex,
    /// claude.ai connectors, Claude Code and Claude Desktop.
    Claude,
    /// Devin CLI and cloud sessions. They send the Rust SDK's default client
    /// name (`rmcp`), so only the `User-Agent` tells them apart. Their model
    /// reads the text blocks and never sees `structuredContent`.
    Devin,
    #[default]
    Other,
}

impl ClientProfile {
    pub(crate) fn from_context(context: &RequestContext<RoleServer>) -> Self {
        let name = context.client_info().map(|client| client.name);
        Self::identify(name.as_deref().unwrap_or_default(), user_agent_product(context).as_deref())
    }

    /// The client name wins; the product only settles an unrecognized one.
    fn identify(name: &str, user_agent: Option<&str>) -> Self {
        match Self::from_client_name(name) {
            Self::Other
                if user_agent
                    .is_some_and(|product| product.to_ascii_lowercase().starts_with("devin-")) =>
            {
                Self::Devin
            }
            profile => profile,
        }
    }

    pub(crate) fn from_client_name(name: &str) -> Self {
        let name = name.trim().to_ascii_lowercase();
        if name.contains("codex") {
            Self::Codex
        } else if name.starts_with("openai-mcp") || name.starts_with("chatgpt") {
            Self::ChatGpt
        } else if name.starts_with("claude") || name.contains("anthropic") {
            Self::Claude
        } else {
            Self::Other
        }
    }

    /// Stable lowercase label for telemetry.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::ChatGpt => "chatgpt",
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::Devin => "devin",
            Self::Other => "other",
        }
    }
}

/// First `User-Agent` product (`name/version`) of an HTTP request, if any.
pub(super) fn user_agent_product(context: &RequestContext<RoleServer>) -> Option<String> {
    let parts = context.extensions.get::<Parts>()?;
    product_token(parts.headers.get(USER_AGENT)?.to_str().ok()?)
}

/// Only a short, plain token is kept: the header is free text from the network.
fn product_token(user_agent: &str) -> Option<String> {
    let product = user_agent.split_ascii_whitespace().next()?;
    let plain = product.bytes().all(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'+' | b'/')
    });
    (plain && product.len() <= MAX_USER_AGENT_PRODUCT_BYTES).then(|| product.to_string())
}

#[cfg(test)]
mod tests {
    use super::{product_token, ClientProfile, MAX_USER_AGENT_PRODUCT_BYTES};

    #[test]
    fn user_agent_identifies_devin_behind_the_sdk_default_name() {
        for product in ["Devin-CLI/3000.18.13", "devin-mcp-client/1.0"] {
            assert_eq!(ClientProfile::identify("rmcp", Some(product)), ClientProfile::Devin);
        }
        assert_eq!(ClientProfile::identify("rmcp", None), ClientProfile::Other);
        assert_eq!(ClientProfile::identify("rmcp", Some("curl/8.0")), ClientProfile::Other);
        // A recognized name is never overridden by the header.
        assert_eq!(
            ClientProfile::identify("openai-mcp", Some("Devin-CLI/1")),
            ClientProfile::ChatGpt
        );
    }

    #[test]
    fn user_agent_product_is_a_bounded_plain_token() {
        let product = product_token("Devin-CLI/3000.18.13 (devin-cli)");
        assert_eq!(product.as_deref(), Some("Devin-CLI/3000.18.13"));
        assert_eq!(product_token(""), None);
        assert_eq!(product_token("evil\"}{/1"), None);
        assert_eq!(product_token(&"a".repeat(MAX_USER_AGENT_PRODUCT_BYTES + 1)), None);
    }

    #[test]
    fn client_names_map_to_families() {
        assert_eq!(ClientProfile::from_client_name("openai-mcp"), ClientProfile::ChatGpt);
        assert_eq!(ClientProfile::from_client_name("openai-mcp (Codex)"), ClientProfile::Codex);
        assert_eq!(ClientProfile::from_client_name("codex-mcp-client"), ClientProfile::Codex);
        assert_eq!(ClientProfile::from_client_name("claude-ai"), ClientProfile::Claude);
        assert_eq!(ClientProfile::from_client_name("claude-code"), ClientProfile::Claude);
        assert_eq!(
            ClientProfile::from_client_name("long-verification-client"),
            ClientProfile::Other
        );
        assert_eq!(ClientProfile::from_client_name(""), ClientProfile::Other);
    }
}
