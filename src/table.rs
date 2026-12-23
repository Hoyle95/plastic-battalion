use crate::colors::Colors;
use sim::{ARMIES, CAP, Skill, Start};

pub const NORMAL: u8 = 2;
pub const FRIEND: u8 = 4;
pub const MODES: [(&str, [u8; ARMIES], usize); 3] = [("1 against 1", [0, 1, 0, 1], 2), ("2 against 2", [0, 1, 0, 1], 4), ("All for themselves", [0, 1, 2, 3], 4)];
pub const PLASTIC: [i32; 4] = [200, 400, 1000, 5000];
pub const MOST: [usize; 3] = [100, 200, CAP];
pub const LONGEST_NAME: usize = 16;
pub const LONGEST_CHAT: usize = 100;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Seat {
    pub who: u8,
    pub joined: bool,
    pub ready: bool,
    pub name: String,
    pub color: u8,
    pub team: u8,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Table {
    pub seats: [Seat; ARMIES],
    pub plastic: usize,
    pub most: usize,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Ask {
    Color,
    Team(u8),
    Ready(bool),
    Name(String),
}

pub fn tidy(text: &str) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let kept: String = words.chars().filter(|c| c.is_ascii_graphic() || *c == ' ' || c.is_alphanumeric()).take(LONGEST_NAME).collect();
    kept.trim().to_string()
}

impl Table {
    pub fn new() -> Table {
        let seats = std::array::from_fn(|n| Seat { who: [FRIEND, NORMAL, 0, 0][n], joined: n == 0, color: n as u8, team: MODES[0].1[n], ..Seat::default() });
        Table { seats, plastic: 1, most: 2 }
    }

    pub fn person(&self, n: usize) -> bool {
        self.seats[n].who == FRIEND && self.seats[n].joined
    }

    pub fn plays(&self, n: usize) -> bool {
        self.seats[n].who > 0 && (self.seats[n].who != FRIEND || self.seats[n].joined)
    }

    pub fn inviting(&self) -> bool {
        self.seats[1..].iter().any(|s| s.who == FRIEND)
    }

    pub fn free(&self) -> Option<usize> {
        self.seats.iter().position(|s| s.who == FRIEND && !s.joined)
    }

    pub fn people(&self) -> usize {
        (0..ARMIES).filter(|n| self.person(*n)).count()
    }

    pub fn title(&self, n: usize) -> String {
        if self.seats[n].name.is_empty() { format!("Player {}", n + 1) } else { self.seats[n].name.clone() }
    }

    pub fn unready(&mut self) {
        self.seats.iter_mut().for_each(|s| s.ready = false);
    }

    pub fn seat(&mut self, n: usize, who: u8) {
        if n == 0 || self.seats[n].who == who {
            return;
        }
        self.open(n);
        self.seats[n].who = who;
        self.unready();
    }

    pub fn open(&mut self, n: usize) {
        if n > 0 {
            (self.seats[n].joined, self.seats[n].ready) = (false, false);
            self.seats[n].name.clear();
        }
    }

    pub fn welcome(&mut self, n: usize, name: &str) {
        self.seats[n].joined = true;
        self.seats[n].name = tidy(name);
    }

    pub fn paint(&mut self, n: usize) {
        let own = self.seats[n].color;
        for step in 1..ARMIES as u8 {
            let next = (own + step) % ARMIES as u8;
            let Some(other) = self.seats.iter().position(|s| s.color == next) else { continue };
            if !self.person(other) {
                (self.seats[n].color, self.seats[other].color) = (next, own);
                return;
            }
        }
    }

    pub fn join_team(&mut self, n: usize, team: u8) {
        if self.seats[n].team != team {
            self.seats[n].team = team;
            self.unready();
        }
    }

    pub fn ask(&mut self, n: usize, ask: Ask) {
        match ask {
            Ask::Color => self.paint(n),
            Ask::Team(team) => self.join_team(n, team % ARMIES as u8),
            Ask::Ready(ready) => self.seats[n].ready = ready,
            Ask::Name(name) => self.seats[n].name = tidy(&name),
        }
    }

    pub fn arrange(&mut self, mode: usize) {
        let (_, teams, armies) = MODES[mode];
        for (n, seat) in self.seats.iter_mut().enumerate() {
            seat.team = teams[n];
            seat.who = match seat.who {
                who if n == 0 || seat.joined => who,
                _ if n >= armies => 0,
                0 => NORMAL,
                who => who,
            };
        }
        self.unready();
    }

    pub fn mode(&self) -> Option<usize> {
        let armies = self.seats.iter().filter(|s| s.who > 0).count();
        MODES.iter().position(|(_, teams, count)| *count == armies && self.seats.iter().zip(teams).all(|(s, t)| s.who == 0 || s.team == *t))
    }

    pub fn opposed(&self) -> bool {
        (1..ARMIES).any(|n| self.plays(n) && self.seats[n].team != self.seats[0].team)
    }

    pub fn agreed(&self) -> bool {
        (1..ARMIES).all(|n| !self.person(n) || self.seats[n].ready)
    }

    pub fn start(&self) -> Start {
        let ai = std::array::from_fn(|n| match self.seats[n].who {
            _ if !self.plays(n) => Skill::Empty,
            1 => Skill::Easy,
            2 => Skill::Normal,
            3 => Skill::Hard,
            _ => Skill::Person,
        });
        Start { ai, team: self.seats.each_ref().map(|s| s.team), plastic: PLASTIC[self.plastic], most: MOST[self.most] }
    }

    pub fn colors(&self) -> Colors {
        self.seats.each_ref().map(|s| s.color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_never_taken_from_people() {
        let mut table = Table::new();
        table.seat(1, FRIEND);
        table.welcome(1, "  Sam \n the\u{202e} great, second of that name ");
        assert_eq!(table.seats[1].name, "Sam the great, s");
        table.paint(0);
        assert_eq!(table.colors(), [2, 1, 0, 3]);
        (2..4).for_each(|n| {
            table.seat(n, FRIEND);
            table.welcome(n, "");
        });
        table.paint(0);
        assert_eq!(table.colors(), [2, 1, 0, 3]);
        assert_eq!(table.title(3), "Player 4");
    }

    #[test]
    fn a_change_to_the_battle_needs_everyone_ready_again() {
        let mut table = Table::new();
        table.seat(1, FRIEND);
        assert!(!table.opposed() && table.free() == Some(1) && table.start().ai[1] == Skill::Empty);
        table.welcome(1, "Sam");
        assert!(table.opposed() && !table.agreed() && table.free().is_none());
        table.ask(1, Ask::Ready(true));
        table.ask(1, Ask::Color);
        assert!(table.agreed());
        table.ask(1, Ask::Team(0));
        assert!(!table.agreed() && !table.opposed());
        table.arrange(0);
        table.ask(1, Ask::Ready(true));
        table.seat(2, 3);
        assert!(!table.agreed());
        table.arrange(1);
        assert_eq!(table.start().ai, [Skill::Person, Skill::Person, Skill::Hard, Skill::Normal]);
        table.arrange(0);
        assert!(table.person(1) && table.start().armies().eq([0, 1]) && table.mode() == Some(0));
    }
}
