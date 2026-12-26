//! The order of several mods' copies of one file, with the user's rules in it (#89): the mod list's order, but where a rule
//! lets one mod win over another, that one comes right behind it, as if it had been moved there for this file only.

/// The order of `count` copies, which are given the lowest first: `over(a, b)` says whether a rule lets `a` win over `b`.
/// Each comes where it was, or right behind the last of those it is to win over when that is further down. Rules that go in a
/// circle say nothing: none of those counts.
#[must_use]
pub fn arrange(count: usize, over: impl Fn(usize, usize) -> bool) -> Vec<usize> {
    let mut beaten: Vec<Vec<usize>> =
        (0..count).map(|a| (0..count).filter(|&b| a != b && over(a, b)).collect()).collect();
    if beaten.iter().all(Vec::is_empty) {
        return (0..count).collect();
    }
    let reach: Vec<Vec<bool>> = (0..count).map(|from| reached(&beaten, from)).collect();
    for (a, its) in beaten.iter_mut().enumerate() {
        its.retain(|&b| !reach[b][a]);
    }
    let mut order = Order { beaten, had_its_turn: vec![false; count], placed: Vec::with_capacity(count) };
    for at in 0..count {
        order.had_its_turn[at] = true;
        order.place(at);
    }
    order.placed
}

/// What a chain of rules from `from` leads to.
fn reached(beaten: &[Vec<usize>], from: usize) -> Vec<bool> {
    let mut seen = vec![false; beaten.len()];
    let mut next = vec![from];
    while let Some(at) = next.pop() {
        for &b in &beaten[at] {
            if !std::mem::replace(&mut seen[b], true) {
                next.push(b);
            }
        }
    }
    seen
}

struct Order {
    /// For each copy, those it is to win over.
    beaten: Vec<Vec<usize>>,
    /// The mod list's order came past it: it only waits for those it wins over.
    had_its_turn: Vec<bool>,
    placed: Vec<usize>,
}

impl Order {
    /// Places `at` unless it has to wait, then those that waited for it.
    fn place(&mut self, at: usize) {
        if self.placed.contains(&at) || !self.beaten[at].iter().all(|b| self.placed.contains(b)) {
            return;
        }
        self.placed.push(at);
        for waiting in 0..self.beaten.len() {
            if self.had_its_turn[waiting] && self.beaten[waiting].contains(&at) {
                self.place(waiting);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The order of the letters of `list` with `rules` (`AC`: A wins over C).
    fn ordered(list: &str, rules: &[&str]) -> String {
        let mods: Vec<char> = list.chars().collect();
        let over = |a: usize, b: usize| rules.iter().any(|r| r.chars().eq([mods[a], mods[b]]));
        arrange(mods.len(), over).into_iter().map(|at| mods[at]).collect()
    }

    #[test]
    fn a_rule_puts_a_mod_right_behind_the_one_it_wins_over() {
        assert_eq!(ordered("ABC", &[]), "ABC");
        assert_eq!(ordered("ABC", &["AC"]), "BCA", "over those in between too");
        assert_eq!(ordered("ABCD", &["AC"]), "BCAD", "and no further");
        assert_eq!(ordered("ABC", &["CA"]), "ABC", "the list says it already");
        assert_eq!(ordered("ABC", &["AX"]), "ABC", "one that has no such file");
    }

    #[test]
    fn several_rules_hold_together() {
        assert_eq!(ordered("ABC", &["AC", "BC"]), "CAB", "the list's order among them");
        assert_eq!(ordered("ABC", &["AB", "BC"]), "CBA", "a chain");
        assert_eq!(ordered("YXZ", &["XY", "YZ"]), "ZYX", "one that moves takes along what wins over it");
        assert_eq!(ordered("ABCD", &["AB", "AD"]), "BCDA", "behind the last of them");
    }

    #[test]
    fn rules_in_a_circle_dont_count() {
        assert_eq!(ordered("AB", &["AB", "BA"]), "AB");
        assert_eq!(ordered("ABCD", &["AB", "BC", "CA"]), "ABCD");
        assert_eq!(ordered("ABCD", &["AB", "BC", "CA", "AD"]), "BCDA", "one outside of it does");
    }
}
