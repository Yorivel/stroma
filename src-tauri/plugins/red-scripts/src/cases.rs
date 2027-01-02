//! Scripts that several mods change, and what has to come of them (#123): one case for each way a merge went wrong or could. Every
//! wrong merge that a user reports becomes one before it is repaired. The lines are written for this, none is from a mod.
//!
//! One rule holds for all: a line in the result is the game's or a mod's, or one the case allows.

use crate::merge::{merge, plain, Merged, Remark};

/// The game's script; a case names lines of it.
const GAME: &str = "\
class CHero
{
	var dmg : float;

	function OnHit( target : CThing )
	{
		var amount : float;

		amount = dmg * 1.5;
		if ( dmg > 5 )
			Warn();
		ShowHit( dmg );
		Save();
	}

	function Heal( amount : float )
	{
		health = health + amount;
	}

	function Rest()
	{
		Heal( 10 );
		Sit();
	}
}
";

/// What a mod makes of the game's script: each text in it another one.
fn a_mod(changes: &[(&str, &str)]) -> String {
    changes.iter().fold(GAME.to_owned(), |text, (from, to)| {
        assert_eq!(text.matches(from).count(), 1, "{from} is there once");
        text.replace(from, to)
    })
}

/// The two mods' scripts put together, `one` winning; each new line has to be in `allowed`.
fn made(one: &str, other: &str, allowed: &[&str]) -> Merged {
    let made = merge(GAME, &[one, other]);
    let known: Vec<String> =
        [GAME, one, other].iter().flat_map(|text| text.lines()).chain(allowed.iter().copied()).map(plain).collect();
    for line in made.text.lines().map(plain) {
        assert!(known.contains(&line), "nobody wrote this line: {line}\n{}", made.text);
    }
    made
}

fn text(made: &Merged) -> String {
    made.text.replace("\r\n", "\n")
}

/// `script` as it is compared: how far its lines are moved in doesn't count.
fn lines(script: &str) -> Vec<String> {
    script.lines().map(plain).collect()
}

/// Both orders: the first one's script comes out whole, and the place is told.
fn clashes(one: &[(&str, &str)], other: &[(&str, &str)]) {
    let (one, other) = (a_mod(one), a_mod(other));
    for (first, second) in [(&one, &other), (&other, &one)] {
        let made = made(first, second, &[]);
        assert_eq!(text(&made), *first);
        assert_eq!(made.clashes.len(), 1, "{:?}", made.clashes);
        assert_eq!(made.clashes[0].mods.iter().map(|(at, _)| *at).collect::<Vec<_>>(), [0, 1]);
    }
}

/// Both orders: this comes out, and nothing is told.
fn goes_together(one: &[(&str, &str)], other: &[(&str, &str)], both: &[(&str, &str)], allowed: &[&str]) {
    let (one, other) = (a_mod(one), a_mod(other));
    for (first, second) in [(&one, &other), (&other, &one)] {
        let made = made(first, second, allowed);
        assert_eq!(lines(&made.text), lines(&a_mod(both)));
        assert_eq!((&made.clashes[..], &made.remarks[..]), (&[][..], &[][..]));
    }
}

/// What is told of three mods: who wins, and who loses there.
fn of_three(mods: [&[(&str, &str)]; 3]) -> Merged {
    let texts = mods.map(a_mod);
    merge(GAME, &texts.each_ref().map(String::as_str))
}

#[test]
fn all_who_lose_are_told() {
    let whose = |made: &Merged| made.clashes[0].mods.iter().map(|(at, _)| *at).collect::<Vec<_>>();
    // (one line, one place where they add, one name)
    assert_eq!(whose(&of_three([&[("1.5", "2")], &[("1.5", "3")], &[("1.5", "3")]])), [0, 1, 2]);
    assert_eq!(whose(&of_three([&[("1.5", "2")], &[("1.5", "3")], &[("1.5", "2")]])), [0, 1]);
    let bonus = |value: &str| {
        let function =
            format!("}}\n\n\tfunction Bonus() : float\n\t{{\n\t\treturn {value};\n\t}}\n\n\tfunction Rest()");
        a_mod(&[("}\n\n\tfunction Rest()", &function)])
    };
    let texts = [bonus("1"), bonus("2"), bonus("2")];
    assert_eq!(whose(&merge(GAME, &texts.each_ref().map(String::as_str))), [0, 1, 2]);
}

#[test]
fn what_else_of_a_loser_is_used_is_counted() {
    let other: &[(&str, &str)] =
        &[("1.5", "3"), ("\t\tSit();\n", "\t\tSit();\n\t\tSleep();\n"), ("health + amount", "amount")];
    let made = of_three([&[("1.5", "2")], other, &[("> 5", "> 6")]]);
    assert_eq!((made.clashes.len(), &made.used[..]), (1, &[1, 2, 1][..]));
    // (a whole function that loses)
    let bonus = |value: &str| format!("\t\tSit();\n\t}}\n\n\tfunction Bonus()\n\t{{\n\t\t{value}();\n\t}}");
    let (one, two) = (bonus("One"), bonus("Two"));
    let made = of_three([&[("\t\tSit();\n\t}", &one)], &[("\t\tSit();\n\t}", &two), ("> 5", "> 6")], &[]]);
    assert_eq!((made.clashes.len(), made.used[1]), (1, 1), "{:?}", made.clashes);
}

#[test]
fn a_number_is_one_value() {
    clashes(&[("1.5", "2.5")], &[("1.5", "1.75")]);
    goes_together(&[("1.5", "2.5")], &[("1.5", "2.5")], &[("1.5", "2.5")], &[]);
}

#[test]
fn a_value_goes_with_its_sign() {
    clashes(&[("* 1.5", "/ 1.5")], &[("* 1.5", "* 0.5")]);
    clashes(&[("> 5", ">= 5")], &[("> 5", "> 10")]);
    clashes(&[("= dmg * 1.5", "+= dmg * 1.5")], &[("= dmg", "= power")]);
    // (the other side of a sign is another value)
    goes_together(
        &[("dmg * 1.5", "power * 1.5")],
        &[("dmg * 1.5", "dmg * 3")],
        &[("dmg * 1.5", "power * 3")],
        &["amount = power * 3;"],
    );
}

#[test]
fn what_an_if_guards_stays_guarded() {
    const LINE: &str = "\t\tShowHit( dmg );\n";
    const GUARDED: &str = "\t\tif ( ShowsHits() )\n\t\t\tShowHit( dmg );\n";
    let count = |line: &str| format!("\t\tCountHit();\n{line}");
    goes_together(&[(LINE, GUARDED)], &[(LINE, &count(LINE))], &[(LINE, &count(GUARDED))], &[]);
    // (another value in the line it guards is no other line)
    goes_together(
        &[(LINE, "\t\tif ( ShowsHits() )\n\t\tShowHit( dmg );\n")],
        &[(LINE, "\t\tShowHit( amount );\n")],
        &[(LINE, "\t\tif ( ShowsHits() )\n\t\tShowHit( amount );\n")],
        &[],
    );
    clashes(
        &[(LINE, "\t\tif ( ShowsHits() )\n\t\tShowHit( dmg );\n")],
        &[(LINE, "\t\tLog();\n\t\tShowHit( amount );\n")],
    );
    clashes(&[(LINE, "\t\tif ( ShowsHits() )\n\t\tShowHit( dmg );\n")], &[(LINE, "")]);
    clashes(
        &[(LINE, "\t\tif ( ShowsHits() )\n\t\tShowHit( dmg );\n")],
        &[(LINE, "\t\tif ( IsNear( target ) )\n\t\tShowHit( dmg );\n")],
    );
}

#[test]
fn what_is_added_beside_a_new_block_stays_outside_of_it() {
    const LINE: &str = "\t\tShowHit( dmg );\n";
    let block = format!("\t\tif ( ShowsHits() ) {{\n{LINE}\t\t}}\n");
    let around = |inside: &str| format!("\t\tBefore();\n{inside}\t\tAfter();\n");
    goes_together(&[(LINE, &block)], &[(LINE, &around(LINE))], &[(LINE, &around(&block))], &[]);
}

#[test]
fn a_change_in_a_new_comment_is_told() {
    const LINE: &str = "amount = dmg * 1.5;";
    clashes(&[(LINE, "// amount = dmg * 1.5;")], &[("1.5", "2")]);
    clashes(&[(LINE, "/* amount = dmg * 1.5; */")], &[("1.5", "2")]);
    clashes(&[(LINE, "/*\n\t\tamount = dmg * 1.5;"), ("\t\tSave();", "\t\t*/\n\t\tSave();")], &[("1.5", "2")]);
    clashes(
        &[("\t\tShowHit( dmg );\n", "\t\t/* off:\n\t\tShowHit( dmg );*/\n")],
        &[("ShowHit( dmg )", "ShowHit( amount )")],
    );
    // (words that are only taken out)
    clashes(&[(LINE, "// amount = dmg * 1.5;")], &[(" * 1.5", "")]);
    clashes(&[(LINE, "/* amount = dmg * 1.5; */")], &[(" * 1.5", "")]);
    // (beside it, both are there)
    goes_together(
        &[(LINE, "amount = dmg * 1.5; // more")],
        &[("1.5", "2")],
        &[(LINE, "amount = dmg * 2; // more")],
        &["amount = dmg * 2; // more"],
    );
}

#[test]
fn brackets_stay_in_pairs() {
    clashes(&[("if ( dmg > 5 )", "if ( (dmg > 5 || Is()) )")], &[("if ( dmg > 5 )", "if ( ( dmg > 5 ) )")]);
}

/// Each function ends where it did, though one that closes too early and another too late have their braces in pairs together.
#[test]
fn a_function_does_not_run_into_the_next() {
    let game = "class CHero\n{\n\tfunction A()\n\t{\n\t\tif ( a )\n\t\t{\n\t\t\tOne();\n\t\t}\n\t}\n\n\tfunction B()\n\t{\n\t\tif ( b )\n\t\t{\n\t\t\tTwo();\n\t\t}\n\t}\n\n\tfunction C()\n\t{\n\t}\n}\n";
    let early = game.replace("\t\t\tOne();\n", "\t\t\tOne();\n\t\t}\n");
    let both = early.replace("\t\t\tTwo();\n\t\t}\n", "\t\t\tTwo();\n");
    let place = |made: &str| crate::functions::out_of_place(made, &[game]).map(|(_, name)| name);
    assert_eq!(crate::functions::depth(&both), 0, "in pairs all the same");
    assert_eq!((place(game), place(&both).as_deref()), (None, Some("A")));
    let late = game
        .replace("\t\t\tOne();\n\t\t}\n", "\t\t\tOne();\n")
        .replace("\tfunction C()\n\t{\n\t}\n", "\tfunction C()\n\t{\n\t}\n\t}\n");
    assert_eq!((crate::functions::depth(&late), place(&late).as_deref()), (0, Some("A")));
}

/// Two mods with the same change, one with an empty line more, have nothing to be told about.
#[test]
fn an_empty_line_is_no_difference() {
    const LINE: &str = "\t\tShowHit( dmg );\n";
    let block = |after: &str| format!("\t\tif ( Is() )\n\t\t{{\n\t\t\tShowHit( dmg );{after}\n\t\t}}\n");
    let (one, other) = (block(""), block("\n"));
    goes_together(&[(LINE, &one)], &[(LINE, &one)], &[(LINE, &one)], &[]);
    for mods in [[&one, &other], [&other, &one]] {
        let made = made(&a_mod(&[(LINE, mods[0])]), &a_mod(&[(LINE, mods[1])]), &[]);
        let said = |text: &str| lines(text).into_iter().filter(|line| !line.is_empty()).collect::<Vec<_>>();
        assert_eq!(said(&made.text), said(&a_mod(&[(LINE, &one)])));
        assert_eq!(made.clashes, []);
    }
}

#[test]
fn two_of_one_name_are_told() {
    let bonus = |value: &str| format!("\tfunction Bonus() : int\n\t{{\n\t\treturn {value};\n\t}}\n\n");
    let before = |name: &str, value: &str| {
        a_mod(&[(&format!("\tfunction {name}("), &format!("{}\tfunction {name}(", bonus(value)))])
    };
    for (one, other) in [(before("Heal", "1"), before("Rest", "2")), (before("Rest", "2"), before("Heal", "1"))] {
        let made = made(&one, &other, &[]);
        assert_eq!(text(&made).matches("function Bonus").count(), 1);
        let used = usize::from(!one.contains("return 1;"));
        assert!(text(&made).contains(["return 1;", "return 2;"][used]), "the first one's");
        assert_eq!(made.clashes.len(), 1, "{:?}", made.clashes);
        assert_eq!(made.clashes[0].function.as_deref(), Some("Bonus"));
        assert_eq!(made.clashes[0].mods[0], (0, ["return 1;", "return 2;"][used].to_owned()));
    }
    // (the same one by both)
    let made = made(&before("Heal", "1"), &before("Rest", "1"), &[]);
    assert_eq!((text(&made).matches("function Bonus").count(), made.clashes.len()), (1, 0));
}

#[test]
fn a_variable_of_two_types_is_told() {
    let (one, other) = ("\tvar dmg : float;\n\tvar extra : int;\n", "\tvar extra : string;\n\tvar dmg : float;\n");
    let (one, other) = (a_mod(&[("\tvar dmg : float;\n", one)]), a_mod(&[("\tvar dmg : float;\n", other)]));
    for (first, second, line) in [(&one, &other, "var extra : int;"), (&other, &one, "var extra : string;")] {
        let made = made(first, second, &[]);
        assert_eq!(text(&made).matches("var extra").count(), 1);
        assert!(text(&made).contains(line), "the first one's");
        assert_eq!(made.clashes.len(), 1, "{:?}", made.clashes);
        assert_eq!(made.clashes[0].mods[0], (0, line.to_owned()));
    }
}

#[test]
fn a_variable_that_starts_with_two_values_is_told() {
    let adds = |value: &str| format!("\tvar extra : int;\n\tdefault extra = {value};\n");
    let one = a_mod(&[("\tvar dmg : float;\n", &format!("{}\tvar dmg : float;\n", adds("1")))]);
    let other = a_mod(&[("\tvar dmg : float;\n", &format!("\tvar dmg : float;\n{}", adds("2")))]);
    for (first, second, line) in [(&one, &other, "default extra = 1;"), (&other, &one, "default extra = 2;")] {
        let made = made(first, second, &[]);
        assert_eq!((text(&made).matches("var extra").count(), text(&made).matches("default extra").count()), (1, 1));
        assert!(text(&made).contains(line), "the first one's");
        assert_eq!((made.clashes.len(), &made.clashes[0].mods[0]), (1, &(0, line.to_owned())));
    }
}

#[test]
fn a_call_that_no_longer_fits_is_told() {
    let one =
        a_mod(&[("Heal( amount : float )", "Heal( amount : float, loud : bool )"), ("Heal( 10 )", "Heal( 10, true )")]);
    let other = a_mod(&[("\t\tSave();\n", "\t\tSave();\n\t\tHeal( Max( 1, 2 ) );\n")]);
    for (first, second, by) in [(&one, &other, (0, 1)), (&other, &one, (1, 0))] {
        let found = made(first, second, &[]).remarks;
        assert_eq!(
            found,
            [Remark::Call { function: "Heal".into(), changed_by: by.0, called_by: by.1, wants: 2, gets: 1 }]
        );
    }
    // (one that may be left out)
    let may = one.replace("loud : bool", "optional loud : bool");
    assert_eq!(made(&may, &other, &[]).remarks, []);
}

#[test]
fn a_call_that_both_add_is_told_and_stays() {
    let one = a_mod(&[("\t\tSave();\n", "\t\tSave();\n\t\tCountHit();\n")]);
    let other = a_mod(&[("\t\tamount = dmg", "\t\tCountHit();\n\t\tamount = dmg")]);
    for (first, second) in [(&one, &other), (&other, &one)] {
        let made = made(first, second, &[]);
        assert_eq!(text(&made).matches("CountHit();").count(), 2);
        assert_eq!(
            made.remarks,
            [Remark::Twice { function: "OnHit".into(), calls: vec!["CountHit();".into()], mods: vec![0, 1] }]
        );
    }
    assert_eq!(made(&one, &one, &[]).remarks, [], "the same change");
    // (two texts are two calls)
    let (one, other) = (one.replace("CountHit()", "Tell( \"a\" )"), other.replace("CountHit()", "Tell( \"b\" )"));
    assert_eq!(made(&one, &other, &[]).remarks, []);
}

#[test]
fn a_value_goes_into_what_another_rewrote() {
    let one = a_mod(&[
        ("\t\tamount = dmg * 1.5;\n", "\t\tPrepare( target );\n\t\tamount = GetBonus() + dmg * 1.5;\n"),
        ("\t\tShowHit( dmg );\n", "\t\tShowHit( dmg, amount );\n"),
    ]);
    let other = a_mod(&[("1.5", "2.25")]);
    for (first, second) in [(&one, &other), (&other, &one)] {
        let made = made(first, second, &["amount = GetBonus() + dmg * 2.25;"]);
        assert_eq!(text(&made), one.replace("1.5", "2.25"));
        assert_eq!(made.clashes, []);
    }
}
