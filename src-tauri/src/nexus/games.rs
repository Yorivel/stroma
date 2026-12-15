//! Which of Nexus Mods' games a Steam game is, for games without a plugin (a plugin says it itself). Nexus's GraphQL
//! API (`games`, no sign-in needed) knows games by name only, not by Steam's number, and the two stores' names differ
//! in small ways ("Crimson Desert Enhanced Edition", "The Elder Scrolls V: Skyrim Special Edition"). So Steam's name
//! is asked for whole and cut shorter at either end, and the longest name Nexus has is the game.

use super::client::Client;
use super::config;
use crate::error::{Error, Result};

/// A game on Nexus Mods.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NexusGame {
    /// Its name in addresses (`cyberpunk2077`).
    pub domain: String,
    /// Nexus's number for it.
    pub id: u64,
    /// Its name as Nexus shows it.
    pub name: String,
}

/// The game on Nexus Mods that the store's `name` means; None when Nexus has none by that name.
pub async fn find(client: &Client, name: &str) -> Result<Option<NexusGame>> {
    const ACTION: &str = "looking up a game";
    const QUERY: &str = "query($filter: GamesSearchFilter) { games(count: 50, filter: $filter) { nodes { id \
                         domainName name } } }";
    let names = names_for(name);
    let any: Vec<_> = names.iter().map(|n| serde_json::json!({ "value": n, "op": "EQUALS" })).collect();
    let body = serde_json::json!({ "query": QUERY, "variables": { "filter": { "op": "OR", "name": any } } });
    let answer: serde_json::Value = client.post_json(ACTION, config::GRAPHQL, &body).await?;
    if let Some(message) = answer.pointer("/errors/0/message").and_then(|m| m.as_str()) {
        return Err(Error::nexus(ACTION, message));
    }
    let nodes = answer.pointer("/data/games/nodes").and_then(|n| n.as_array()).cloned().unwrap_or_default();
    let games = nodes.iter().filter_map(|node| {
        Some(NexusGame {
            domain: node.get("domainName")?.as_str()?.to_owned(),
            id: node.get("id")?.as_u64()?,
            name: node.get("name")?.as_str()?.to_owned(),
        })
    });
    Ok(best(&names, games.collect()))
}

/// The names to ask for, best first: the whole name, then shorter ones, longest first. The end is cut a word at a
/// time (editions, subtitles), but never right before a number, which would name another game of the series ("Hades
/// II"); the start too, down to two words (a series' or a maker's name in front).
fn names_for(name: &str) -> Vec<String> {
    let name = name.replace(['™', '®', '©'], "");
    let words: Vec<&str> = name.split_whitespace().collect();
    let heads = (1..=words.len()).filter(|&n| !words.get(n).is_some_and(|next| is_number(next))).map(|n| &words[..n]);
    let tails = (1..words.len().saturating_sub(1)).map(|n| &words[n..]);
    let mut names: Vec<String> =
        heads.chain(tails).map(|w| w.join(" ").trim_end_matches([' ', ':', '-', '–']).to_owned()).collect();
    names.retain(|n| !n.is_empty());
    names.sort_by_key(|n| std::cmp::Reverse(n.chars().count()));
    names.dedup();
    names
}

/// Whether a word is a number of a series: `2`, `2077`, `III:`.
fn is_number(word: &str) -> bool {
    let word = word.trim_end_matches(|c: char| !c.is_alphanumeric());
    !word.is_empty() && (word.chars().all(|c| c.is_ascii_digit()) || word.chars().all(|c| matches!(c, 'I' | 'V' | 'X')))
}

/// The game among `games` whose name comes first in `names`.
fn best(names: &[String], games: Vec<NexusGame>) -> Option<NexusGame> {
    let place = |game: &NexusGame| names.iter().position(|n| n.to_lowercase() == game.name.trim().to_lowercase());
    games.into_iter().filter_map(|g| Some((place(&g)?, g))).min_by_key(|(place, _)| *place).map(|(_, game)| game)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(steam: &str, on_nexus: &[&str]) -> Option<String> {
        let games = on_nexus.iter().map(|n| NexusGame { domain: String::new(), id: 1, name: (*n).into() }).collect();
        best(&names_for(steam), games).map(|g| g.name)
    }

    #[test]
    fn a_game_is_found_by_the_longest_name_nexus_has() {
        assert_eq!(found("Cyberpunk 2077", &["Cyberpunk 2077"]).as_deref(), Some("Cyberpunk 2077"));
        assert_eq!(found("ELDEN RING™", &["Elden Ring"]).as_deref(), Some("Elden Ring"));
        assert_eq!(found("Control Ultimate Edition", &["Control"]).as_deref(), Some("Control"));
        assert_eq!(
            found("The Elder Scrolls V: Skyrim Special Edition", &["Skyrim", "Skyrim Special Edition"]).as_deref(),
            Some("Skyrim Special Edition")
        );
        assert_eq!(
            found("The Witcher 3: Wild Hunt", &["The Witcher 3", "The Witcher"]).as_deref(),
            Some("The Witcher 3")
        );
    }

    #[test]
    fn another_game_of_the_series_is_not_it() {
        assert_eq!(found("Hades II", &["Hades"]), None);
        assert_eq!(found("Risk of Rain 2", &["Risk of Rain"]), None);
        assert_eq!(found("Kingdom Come: Deliverance II", &["Kingdom Come: Deliverance"]), None);
    }
}
