//! What the account's Nexus Mods settings say of adult content ("Show adult content", which Nexus gives only to an
//! account that passed its age check, and "Blur adult images"). Nexus's API returns adult pages to anyone and leaves
//! the filtering to the app (its Terms of Service, "How we protect children"), so Stroma shows them only to an account
//! that has them on there. It has no switch of its own: that would be a way round the age check.

use serde::Serialize;

use super::client::{Client, Credential};
use crate::error::{Error, Result};

/// The account's choice; the default hides all of it (no one signed in, or Nexus couldn't say).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Adult {
    /// Adult mods and collections show.
    pub shown: bool,
    /// Their pictures don't.
    pub blurred: bool,
}

/// Reads the account's choice.
///
/// # Errors
///
/// When Nexus can't be reached, refuses, or answers something else.
pub async fn fetch(client: &Client, credential: &Credential) -> Result<Adult> {
    const ACTION: &str = "reading your content settings";
    const QUERY: &str = "{ preferences { adult adultBlurImages } }";
    let answer = client.graphql(ACTION, QUERY, serde_json::json!({}), Some(credential)).await?;
    from(&answer).ok_or_else(|| Error::nexus(ACTION, "Nexus Mods didn't say"))
}

/// The choice in Nexus's answer; none: it isn't there.
fn from(answer: &serde_json::Value) -> Option<Adult> {
    let shown = answer.pointer("/preferences/adult")?.as_bool()?;
    // (missing: the careful reading)
    let blurred = answer.pointer("/preferences/adultBlurImages").and_then(serde_json::Value::as_bool).unwrap_or(true);
    Some(Adult { shown, blurred })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_unless_nexus_says_otherwise() {
        assert_eq!(Adult::default(), Adult { shown: false, blurred: false });
        let read = |text: &str| from(&serde_json::from_str(text).unwrap());
        let on = r#"{"preferences":{"adult":true,"adultBlurImages":false}}"#;
        assert_eq!(read(on), Some(Adult { shown: true, blurred: false }));
        assert_eq!(read(r#"{"preferences":{"adult":true}}"#), Some(Adult { shown: true, blurred: true }));
        assert_eq!(read(r#"{"preferences":null}"#), None);
        assert_eq!(read("null"), None);
    }

    /// With the sign-in kept on this PC: prints the choice, nothing else.
    #[tokio::test]
    #[ignore = "asks Nexus Mods with the account signed in on this PC"]
    async fn the_real_account() {
        let nexus = crate::nexus::Nexus::new().unwrap();
        let read = fetch(nexus.client(), &nexus.credential().await.unwrap()).await;
        println!("{read:?}");
        assert!(read.is_ok());
    }
}
