use crate::colors::{COLORS, Colors};
use sim::{ARMIES, CAP, Skill, Start};
use std::ops::RangeInclusive;

pub const NORMAL: u8 = 2;
pub const FRIEND: u8 = 4;
pub const PLASTIC: RangeInclusive<i32> = 0..=10000;
pub const MOST: RangeInclusive<usize> = 10..=CAP;
pub const LOBBY: usize = 16;
pub const PLACES: usize = ARMIES + LOBBY;
pub const HOST: u8 = 0;
pub const TEAMS: [&str; 27] = [
    "None", "Alfa", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf", "Hotel", "India", "Juliett", "Kilo", "Lima", "Mike",
    "November", "Oscar", "Papa", "Quebec", "Romeo", "Sierra", "Tango", "Uniform", "Victor", "Whiskey", "X-ray", "Yankee", "Zulu",
];
pub const LONGEST_NAME: usize = 16;
pub const LONGEST_CHAT: usize = 100;
pub const EVERYONE: u8 = 0;
pub const TEAM: u8 = 1;
pub const SPECTATORS: u8 = 2;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Seat {
    pub who: u8,
    pub joined: bool,
    pub ready: bool,
    pub id: u8,
    pub name: String,
    pub color: u8,
    pub team: u8,
    pub spot: u8,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Watcher {
    pub id: u8,
    pub name: String,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Table {
    pub seats: [Seat; ARMIES],
    pub watchers: [Option<Watcher>; LOBBY],
    pub plastic: i32,
    pub most: usize,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Ask {
    Color(u8),
    Team(u8),
    Ready(bool),
    Name(String),
    Watch,
}

pub fn tidy(text: &str) -> String {
    meet::proper(text, LONGEST_NAME)
}

impl Table {
    pub fn new(name: &str) -> Table {
        let seats = std::array::from_fn(|n| Seat { who: [FRIEND, NORMAL, FRIEND, FRIEND][n], joined: n == 0, color: n as u8, spot: n as u8, ..Seat::default() });
        let mut table = Table { seats, watchers: Default::default(), plastic: 400, most: 500 };
        table.seats[0].name = tidy(name);
        table
    }

    pub fn person(&self, n: usize) -> bool {
        self.seats.get(n).is_some_and(|s| s.who == FRIEND && s.joined)
    }

    pub fn id(&self, place: usize) -> Option<u8> {
        match place.checked_sub(ARMIES) {
            None => self.person(place).then(|| self.seats[place].id),
            Some(n) => self.watchers.get(n)?.as_ref().map(|w| w.id),
        }
    }

    pub fn place(&self, id: u8) -> Option<usize> {
        (0..PLACES).find(|p| self.id(*p) == Some(id))
    }

    pub fn host(&self) -> usize {
        self.place(HOST).unwrap_or(0)
    }

    pub fn computer(&self, n: usize) -> bool {
        self.seats.get(n).is_some_and(|s| (1..FRIEND).contains(&s.who))
    }

    pub fn plays(&self, n: usize) -> bool {
        self.seats[n].who > 0 && (self.seats[n].who != FRIEND || self.seats[n].joined)
    }

    fn spare(&self) -> Option<usize> {
        self.watchers.iter().position(|w| w.is_none())
    }

    pub fn players(&self) -> usize {
        (0..ARMIES).filter(|n| self.person(*n)).count()
    }

    pub fn people(&self) -> usize {
        self.players() + self.watchers.iter().flatten().count()
    }

    pub fn name(&self, place: usize) -> &str {
        match place.checked_sub(ARMIES) {
            None => &self.seats[place].name,
            Some(n) => self.watchers.get(n).and_then(|w| w.as_ref()).map_or("", |w| &w.name),
        }
    }

    pub fn title(&self, place: usize) -> String {
        match (self.name(place), place.checked_sub(ARMIES)) {
            ("", None) => format!("Player {}", place + 1),
            ("", Some(n)) => format!("Spectator {}", n + 1),
            (name, _) => name.to_string(),
        }
    }

    pub fn unready(&mut self) {
        self.seats.iter_mut().for_each(|s| s.ready = false);
    }

    pub fn seat(&mut self, n: usize, who: u8) {
        if self.id(n) == Some(HOST) || self.seats[n].who == who {
            return;
        }
        self.open(n);
        self.seats[n].who = who;
        self.unready();
    }

    pub fn open(&mut self, place: usize) {
        if self.id(place) == Some(HOST) {
            return;
        }
        self.clear(place);
    }

    fn clear(&mut self, place: usize) {
        match place.checked_sub(ARMIES) {
            None => {
                let seat = &mut self.seats[place];
                (seat.joined, seat.ready, seat.id) = (false, false, HOST);
                seat.name.clear();
            }
            Some(n) => self.watchers[n] = None,
        }
    }

    fn settle(&mut self, n: usize, who: Watcher) {
        let seat = &mut self.seats[n];
        (seat.who, seat.joined, seat.ready, seat.id, seat.name) = (FRIEND, true, false, who.id, who.name);
    }

    pub fn welcome(&mut self, id: u8, name: &str) -> Option<usize> {
        let n = self.spare().filter(|_| self.people() < LOBBY)?;
        self.watchers[n] = Some(Watcher { id, name: tidy(name) });
        Some(ARMIES + n)
    }

    pub fn watch(&mut self, n: usize) -> bool {
        let (Some(id), Some(spare)) = (self.id(n).filter(|_| n < ARMIES), self.spare()) else { return false };
        self.watchers[spare] = Some(Watcher { id, name: self.seats[n].name.clone() });
        self.clear(n);
        self.unready();
        true
    }

    pub fn sit(&mut self, id: u8, n: usize) {
        let Some(from) = self.place(id).filter(|p| *p != n) else { return };
        let mover = Watcher { id, name: self.name(from).to_string() };
        let other = self.id(n).map(|id| Watcher { id, name: self.seats[n].name.clone() });
        self.clear(from);
        match (other, from.checked_sub(ARMIES)) {
            (Some(other), None) => self.settle(from, other),
            (other, Some(w)) => self.watchers[w] = other,
            (None, None) => {}
        }
        self.settle(n, mover);
        self.unready();
    }

    pub fn limit(&mut self, plastic: i32, most: usize) {
        let new = (plastic.clamp(*PLASTIC.start(), *PLASTIC.end()), most.clamp(*MOST.start(), *MOST.end()));
        if new != (self.plastic, self.most) {
            (self.plastic, self.most) = new;
            self.unready();
        }
    }

    pub fn painted(&self, color: u8) -> Option<usize> {
        (0..ARMIES).find(|n| self.plays(*n) && self.seats[*n].color == color)
    }

    pub fn paint(&mut self, n: usize, color: u8) {
        if color as usize >= COLORS || self.painted(color).is_some() {
            return;
        }
        let own = self.seats[n].color;
        self.seats.iter_mut().filter(|s| s.color == color).for_each(|s| s.color = own);
        (self.seats[n].color, self.seats[n].ready) = (color, false);
    }

    pub fn join_team(&mut self, n: usize, team: u8) {
        if self.seats[n].team != team && (team as usize) < TEAMS.len() {
            (self.seats[n].team, self.seats[n].ready) = (team, false);
        }
    }

    pub fn rename(&mut self, place: usize, name: &str) {
        match place.checked_sub(ARMIES) {
            None => self.seats[place].name = tidy(name),
            Some(n) => self.watchers[n].iter_mut().for_each(|w| w.name = tidy(name)),
        }
    }

    pub fn ask(&mut self, place: usize, ask: Ask) {
        match ask {
            Ask::Name(name) => self.rename(place, &name),
            _ if place >= ARMIES => {}
            Ask::Watch => _ = self.watch(place),
            Ask::Color(_) | Ask::Team(_) if self.seats[place].ready => {}
            Ask::Color(color) => self.paint(place, color),
            Ask::Team(team) => self.join_team(place, team),
            Ask::Ready(ready) => self.seats[place].ready = ready,
        }
    }

    pub fn sides(&self) -> [u8; ARMIES] {
        std::array::from_fn(|n| match self.seats[n].team {
            0 => n as u8,
            team => self.seats.iter().position(|s| s.team == team).unwrap_or(n) as u8,
        })
    }

    pub fn opposed(&self) -> bool {
        let sides = self.sides();
        let mut teams = (0..ARMIES).filter(|n| self.plays(*n)).map(|n| sides[n]);
        let first = teams.next();
        teams.any(|t| Some(t) != first)
    }

    pub fn agreed(&self) -> bool {
        (0..ARMIES).all(|n| !self.person(n) || self.seats[n].id == HOST || self.seats[n].ready)
    }

    pub fn start(&self) -> Start {
        let ai = std::array::from_fn(|n| match self.seats[n].who {
            _ if !self.plays(n) => Skill::Empty,
            1 => Skill::Easy,
            2 => Skill::Normal,
            3 => Skill::Hard,
            _ => Skill::Person,
        });
        Start { ai, team: self.sides(), spot: self.seats.each_ref().map(|s| s.spot), plastic: self.plastic, most: self.most, ..Start::default() }
    }

    pub fn spot(&self, n: usize) -> Option<usize> {
        self.seats.get(n).filter(|s| s.who > 0).map(|s| s.spot as usize)
    }

    pub fn starts(&self, spot: usize) -> Option<usize> {
        (0..ARMIES).find(|n| self.spot(*n) == Some(spot))
    }

    pub fn trade(&mut self, n: usize, spot: usize) {
        let Some(own) = self.spot(n).filter(|s| *s != spot) else { return };
        let Some(other) = self.seats.iter().position(|s| s.spot as usize == spot) else { return };
        (self.seats[n].spot, self.seats[other].spot) = (spot as u8, own as u8);
        self.unready();
    }

    pub fn colors(&self) -> Colors {
        self.seats.each_ref().map(|s| s.color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_never_taken_from_an_army() {
        let mut table = Table::new("");
        table.seat(1, FRIEND);
        table.welcome(1, "  Sam \n the\u{202e} great, second of that name ");
        table.sit(1, 1);
        assert_eq!(table.seats[1].name, "Sam the great, s");
        table.paint(0, 1);
        table.paint(0, COLORS as u8);
        assert_eq!(table.colors(), [0, 1, 2, 3]);
        table.paint(0, 2);
        assert_eq!(table.colors(), [2, 1, 0, 3]);
        table.ask(1, Ask::Color(COLORS as u8 - 1));
        table.ask(1, Ask::Color(2));
        assert_eq!(table.colors(), [2, COLORS as u8 - 1, 0, 3]);
        assert_eq!(table.title(3), "Player 4");
        table.ask(1, Ask::Name("Hitler".into()));
        assert_eq!(table.title(1), "Player 2");
    }

    #[test]
    fn a_change_to_the_battle_needs_everyone_ready_again() {
        let mut table = Table::new("");
        table.seat(1, FRIEND);
        assert!(!table.opposed() && table.start().ai[1] == Skill::Empty);
        assert_eq!(table.welcome(1, "Sam"), Some(4));
        assert!(!table.opposed() && table.agreed());
        table.sit(1, 1);
        assert!(table.opposed() && !table.agreed());
        table.ask(1, Ask::Ready(true));
        table.ask(1, Ask::Color(7));
        table.ask(1, Ask::Team(4));
        assert!(table.agreed() && (table.seats[1].color, table.seats[1].team) == (1, 0), "ready means settled");
        table.ask(1, Ask::Ready(false));
        table.ask(1, Ask::Color(7));
        assert_eq!(table.seats[1].color, 7);
        table.ask(1, Ask::Ready(true));
        table.paint(0, 5);
        assert!(table.agreed(), "someone else's colour");
        table.paint(1, 6);
        assert!(!table.agreed());
        table.ask(1, Ask::Ready(true));
        assert_eq!(table.start().team, [0, 1, 2, 3]);
        table.ask(1, Ask::Ready(false));
        table.ask(1, Ask::Team(26));
        table.ask(1, Ask::Team(27));
        assert!(table.seats[1].team == 26 && table.opposed() && !table.agreed());
        table.join_team(0, 26);
        table.join_team(3, 1);
        assert_eq!(table.start().team, [0, 0, 2, 3]);
        assert!(!table.agreed() && !table.opposed());
        table.ask(1, Ask::Ready(true));
        table.seat(2, 3);
        assert!(!table.agreed() && table.opposed());
        assert_eq!(table.start().ai, [Skill::Person, Skill::Person, Skill::Hard, Skill::Empty]);
    }

    #[test]
    fn a_new_colour_or_team_only_unreadies_its_player() {
        let mut table = Table::new("");
        for n in 1..=3 {
            table.seat(n, FRIEND);
            table.welcome(n as u8, "Sam");
            table.sit(n as u8, n);
        }
        let ready = |t: &Table| [1, 2, 3].map(|n| t.seats[n].ready);
        (1..=3).for_each(|n| table.ask(n, Ask::Ready(true)));
        table.join_team(0, 5);
        table.paint(0, 8);
        table.join_team(1, 0);
        assert_eq!(ready(&table), [true; 3]);
        table.join_team(1, 5);
        assert_eq!(ready(&table), [false, true, true]);
        table.paint(3, 9);
        assert_eq!(ready(&table), [false, true, false]);
        table.ask(1, Ask::Team(6));
        table.ask(2, Ask::Team(6));
        assert_eq!((ready(&table), table.seats[1].team, table.seats[2].team), ([false, true, false], 6, 0));
        (1..=3).for_each(|n| table.ask(n, Ask::Ready(true)));
        table.limit(900, 200);
        assert_eq!(ready(&table), [false; 3]);
    }

    #[test]
    fn people_watch_until_they_are_put_in() {
        let mut table = Table::new("Al");
        table.seat(1, FRIEND);
        let places: Vec<_> = (1..=LOBBY as u8).map(|id| table.welcome(id, "Sam")).collect();
        assert!(places[..LOBBY - 1].iter().enumerate().all(|(n, p)| *p == Some(ARMIES + n)) && places[LOBBY - 1].is_none());
        assert_eq!((table.people(), table.players()), (LOBBY, 1));
        table.rename(5, "Kit");
        table.sit(1, 1);
        assert_eq!((table.people(), table.place(1), table.welcome(99, "Late")), (LOBBY, Some(1), None));
        let mut all = table.clone();
        assert!(all.watch(0) && all.watch(1) && all.watchers.iter().all(|w| w.is_some()));
        table.ask(1, Ask::Ready(true));
        table.sit(2, 1);
        assert_eq!((table.place(2), table.place(1), table.title(1).as_str(), table.title(5).as_str()), (Some(1), Some(5), "Kit", "Sam"));
        assert!(!table.agreed());
        table.ask(5, Ask::Color(9));
        assert_eq!(table.colors(), [0, 1, 2, 3]);
        table.ask(1, Ask::Watch);
        assert_eq!((table.place(2), table.seats[1].who, table.seats[1].joined), (Some(4), FRIEND, false));
    }

    #[test]
    fn starting_places_are_traded() {
        let mut table = Table::new("Al");
        assert_eq!(table.start().spot, [0, 1, 2, 3]);
        table.trade(0, 1);
        assert_eq!(table.start().spot, [1, 0, 2, 3]);
        table.trade(0, 3);
        assert_eq!((table.start().spot, table.starts(1), table.starts(3)), ([3, 0, 2, 1], Some(3), Some(0)));
        table.trade(0, 1);
        (2..4).for_each(|n| table.seat(n, NORMAL));
        table.trade(0, 3);
        assert_eq!(table.start().spot, [3, 0, 2, 1]);
        table.seat(3, FRIEND);
        table.trade(2, 1);
        assert_eq!((table.start().spot, table.starts(2)), ([3, 0, 1, 2], Some(3)));
        table.seat(2, FRIEND);
        assert_eq!((table.start().spot[..2].to_vec(), table.starts(0)), (vec![3, 0], Some(1)));
        let mut all = table.start().spot;
        all.sort_unstable();
        assert_eq!(all, [0, 1, 2, 3]);
    }

    #[test]
    fn the_host_can_watch_computers_fight() {
        let mut table = Table::new("Al");
        assert!(table.watch(0));
        assert_eq!((table.host(), table.title(4).as_str(), table.people()), (4, "Al", 1));
        assert!(!table.opposed());
        table.seat(0, 3);
        assert!(table.opposed() && table.agreed());
        assert_eq!(table.start().ai, [Skill::Hard, Skill::Normal, Skill::Empty, Skill::Empty]);
        table.open(4);
        assert_eq!(table.host(), 4);
        table.sit(HOST, 1);
        assert_eq!((table.host(), table.start().ai[1]), (1, Skill::Person));
    }
}
