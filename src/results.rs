use crate::battle::{Battle, Setup};
use crate::colors::NAMES;
use crate::menu::SAYS;
use crate::table::{TEAMS, Table};
use sim::{ARMIES, Skill};
use ui::Values;

#[derive(Clone, Default)]
pub struct Roster {
    names: [String; ARMIES],
    people: [bool; ARMIES],
    plays: [bool; ARMIES],
    pub teams: [u8; ARMIES],
}

fn machine(skill: Skill) -> String {
    SAYS[match skill {
        Skill::Easy => 1,
        Skill::Hard => 3,
        _ => 2,
    }].into()
}

impl Roster {
    fn new(teams: [u8; ARMIES], setup: &Setup, person: impl Fn(usize) -> Option<String>) -> Roster {
        let ai = setup.start.ai;
        let based = setup.count == 0;
        let people = std::array::from_fn(|n| person(n).is_some());
        Roster { names: std::array::from_fn(|n| person(n).unwrap_or_else(|| machine(ai[n]))), people, plays: ai.map(|s| based && s != Skill::Empty), teams }
    }

    pub fn shared(table: &Table, setup: &Setup) -> Roster {
        Self::new(table.seats.each_ref().map(|s| s.team), setup, |n| table.person(n).then(|| table.title(n)))
    }

    pub fn alone(nick: &str, teams: [u8; ARMIES], setup: &Setup) -> Roster {
        Self::new(teams, setup, |n| (n == 0 && !setup.watch).then(|| if nick.is_empty() { "You".into() } else { nick.into() }))
    }

    fn name(&self, n: usize, here: bool, won: bool) -> String {
        let name = &self.names[n];
        match (self.people[n] && !here, won) {
            (true, true) => format!("AI (was {name})"),
            (true, _) => format!("{name} (left)"),
            _ => name.clone(),
        }
    }

    fn title(&self, winners: &[usize], here: impl Fn(usize) -> bool) -> String {
        match *winners {
            [one] => format!("{} won", self.name(one, here(one), true)),
            [first, ..] if self.teams[first] > 0 => format!("Team {} won", TEAMS[self.teams[first] as usize]),
            _ => winners.iter().map(|n| self.name(*n, here(*n), true)).collect::<Vec<_>>().join(" and ") + " won",
        }
    }

    pub fn show(&self, values: &mut Values, battle: &Battle) {
        let here = |n: usize| battle.link.as_ref().is_none_or(|l| n == l.side as usize || l.trouble.is_some() || l.table.person(n));
        let over = battle.winner().unwrap_or(0);
        let won = |n: usize| battle.board.team[n] == over;
        let mut all: Vec<usize> = (0..ARMIES).filter(|n| self.plays[*n]).collect();
        all.sort_by_key(|n| !won(*n));
        let winners: Vec<usize> = all.iter().copied().filter(|n| won(*n)).collect();
        let title = if winners.is_empty() { if battle.won() == Some(true) { "You won" } else { "You lost" }.into() } else { self.title(&winners, here) };
        values.set("finale.title", format_args!("{title}"));
        let own = match (battle.watching && !battle.beaten, won(battle.side as usize)) {
            _ if winners.is_empty() => "",
            (true, _) => "",
            (_, true) => "You won the battle",
            _ => "You lost the battle",
        };
        values.set("finale.own", format_args!("{own}"));
        values.rows("ranking", all.len());
        for (row, n) in all.into_iter().enumerate() {
            let mut put = |field: &str, value: std::fmt::Arguments| values.put("ranking", row, field, value);
            put("name", format_args!("{}", self.name(n, here(n), won(n))));
            put("color", format_args!("{}", NAMES[battle.colors[n] as usize]));
            put("team", format_args!("{}", if self.teams[n] > 0 { TEAMS[self.teams[n] as usize] } else { "" }));
            put("won", format_args!("{}", if won(n) { "yes" } else { "" }));
        }
        let (button, after) = match &battle.link {
            Some(link) if battle.shared() => match (&link.trouble, link.hosting()) {
                (Some(trouble), _) => ("Play again with AI", trouble.clone()),
                (_, true) => ("Back to the lobby", String::new()),
                _ => ("", format!("Waiting for {} to go back to the lobby", link.table.title(link.table.host()))),
            },
            _ => ("Play again", String::new()),
        };
        values.set("finale.button", format_args!("{button}"));
        values.set("finale.after", format_args!("{after}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_winner_is_named() {
        let mut table = Table::new("Sam");
        table.welcome(7, "Alex");
        table.sit(7, 2);
        table.seat(3, 3);
        let setup = Setup { start: table.start(), ..Setup::new(0, sim::Rules { roam: [false, true], fight: true }) };
        let roster = Roster::shared(&table, &setup);
        let all = |_| true;
        assert_eq!([0, 2, 1, 3].map(|n| roster.title(&[n], all)), ["Sam won", "Alex won", "Normal AI won", "Hard AI won"]);
        assert_eq!(roster.title(&[2], |n| n != 2), "AI (was Alex) won");
        assert_eq!((roster.name(2, false, false), roster.name(1, false, false)), ("Alex (left)".into(), "Normal AI".into()));
        table.join_team(0, 1);
        table.join_team(2, 1);
        assert_eq!(Roster::shared(&table, &setup).title(&[0, 2], all), "Team Alfa won");
        assert_eq!(Roster::shared(&table, &setup).title(&[0], all), "Sam won");
        assert_eq!(Roster::alone("", [0; ARMIES], &setup).title(&[0], all), "You won");
    }
}
