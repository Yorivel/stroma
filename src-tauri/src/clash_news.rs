//! What a launch tells of places where the mods contradict each other (#123): each once, all of them in one message. The
//! Conflicts view has them with their lines.

use std::collections::BTreeSet;

use serde::Serialize;
use stroma_game_api::{Clash, Settled};
use stroma_vfs::Layer;

use crate::library::load_order::LoadOrder;
use crate::session::owner;

/// A place in a file that two mods change, each in its way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Between {
    winner: String,
    loser: String,
    /// The place: two of one place are told as one.
    place: String,
    /// Whether it wins as it is lower in the list.
    is_lower: bool,
    /// What it is known by: the mods, the file, and what each has. (Without the line, which an update of the game moves.)
    pub what: String,
}

/// What of `clashes` counts for the user: not what they ignore. `layers`: those the clashes' numbers mean.
pub fn between(clashes: &[Clash], order: &LoadOrder, layers: &[Layer]) -> Vec<Between> {
    let ignored = order.ignored_conflicts();
    let one = |clash: &Clash| {
        let (winner, loser) = (owner(&layers[clash.won.order]).to_owned(), owner(&layers[clash.lost.order]).to_owned());
        let what = format!("{winner} | {loser} | {} | {} | {}", clash.file, clash.gets, clash.instead);
        Between {
            place: format!("{} {}", clash.file, clash.at.as_deref().unwrap_or_default()),
            is_lower: clash.settled == Settled::Later && clash.won.order > clash.lost.order,
            what,
            winner,
            loser,
        }
    };
    let all = clashes.iter().map(|clash| (clash, one(clash)));
    let counts = |(clash, one): &(&Clash, Between)| {
        one.winner != one.loser && !ignored.has(&clash.file, &one.loser, &one.winner)
    };
    all.filter(counts).map(|(_, one)| one).collect()
}

/// The one message for all of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct News {
    message: String,
    /// The mod at which the Conflicts view shows them.
    at: String,
}

/// The message for `new`; None: there is none.
pub fn news(new: &[Between]) -> Option<News> {
    let first = new.first()?;
    let count = |of: fn(&Between) -> &str| new.iter().map(of).collect::<BTreeSet<_>>().len();
    let places = match count(|one| &one.place) {
        1 => "one place".to_owned(),
        many => format!("{many} places"),
    };
    let mods: BTreeSet<&str> = new.iter().flat_map(|one| [one.winner.as_str(), &one.loser]).collect();
    let message = if mods.len() > 2 {
        format!("{} mods change the same lines in {places}. Of each, one mod's are used.", mods.len())
    } else {
        let (winner, loser) = (&first.winner, &first.loser);
        let why = match (count(|one| &one.winner), new.iter().all(|one| one.is_lower)) {
            (1, true) => format!("'{winner}' wins, as it is lower in the list."),
            (1, false) => format!("'{winner}' wins."),
            _ => "Each wins in some of them.".to_owned(),
        };
        format!("'{winner}' and '{loser}' change the same lines in {places}. {why}")
    };
    Some(News { message, at: first.loser.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(winner: &str, loser: &str, place: &str) -> Between {
        let [winner, loser, place] = [winner, loser, place].map(str::to_owned);
        Between { what: format!("{winner} {loser} {place}"), winner, loser, place, is_lower: true }
    }

    fn message(new: &[Between]) -> String {
        news(new).unwrap().message
    }

    #[test]
    fn all_new_ones_are_one_message() {
        assert_eq!(news(&[]), None);
        let (a, b) = (one("Harder Fights", "Easy Stamina", "a 1"), one("Harder Fights", "Easy Stamina", "a 2"));
        assert_eq!(
            message(&[a.clone(), b.clone()]),
            "'Harder Fights' and 'Easy Stamina' change the same lines in 2 places. 'Harder Fights' wins, as it is lower in \
             the list."
        );
        assert!(
            message(&[a.clone(), one("Easy Stamina", "Harder Fights", "b 1")]).ends_with("Each wins in some of them.")
        );
        // (by a rule, from above)
        assert!(message(&[Between { is_lower: false, ..b }]).ends_with("in one place. 'Harder Fights' wins."));
        let third = one("Harder Fights", "Third", "a 1");
        assert_eq!(message(&[a, third]), "3 mods change the same lines in one place. Of each, one mod's are used.");
    }
}
