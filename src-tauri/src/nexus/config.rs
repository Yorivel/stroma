//! Nexus Mods' addresses (from its discovery document, `users.nexusmods.com/.well-known/openid-configuration`,
//! read 2026-11-18), the scopes Stroma asks for, and Stroma's client id.

/// Where the browser signs in.
pub const AUTHORIZE: &str = "https://users.nexusmods.com/oauth/authorize";
/// Where codes and refresh tokens become tokens.
pub const TOKEN: &str = "https://users.nexusmods.com/oauth/token";
/// Where a sign-out revokes the tokens.
pub const REVOKE: &str = "https://users.nexusmods.com/oauth/revoke";
/// Who is signed in.
pub const USERINFO: &str = "https://users.nexusmods.com/oauth/userinfo";
/// The REST API (download links, mod and file details, update checks).
pub const API: &str = "https://api.nexusmods.com";
/// Nexus Mods' GraphQL API (v2): looking up a file by its hash needs no sign-in.
pub const GRAPHQL: &str = "https://api.nexusmods.com/v2/graphql";

/// The scopes asked for: `openid` for the account's name, picture and membership, `public` for the API. To be
/// confirmed with Nexus when it registers Stroma.
pub const SCOPES: &str = "openid public";

/// Why a build can't sign in.
pub const NOT_REGISTERED: &str = "this build of Stroma has no Nexus Mods client id yet (Stroma isn't registered)";

/// Stroma's client id, from the `STROMA_NEXUS_CLIENT_ID` environment variable at build time. `None` until Nexus
/// registers Stroma: everything Nexus-related then says so instead of trying.
pub fn client_id() -> Option<&'static str> {
    option_env!("STROMA_NEXUS_CLIENT_ID").filter(|id| !id.trim().is_empty())
}
