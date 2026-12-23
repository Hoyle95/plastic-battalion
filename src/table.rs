use crate::colors::Colors;
use sim::{ARMIES, CAP, Skill, Start};

pub const NORMAL: u8 = 2;
pub const FRIEND: u8 = 4;
pub const MODES: [(&str, [u8; ARMIES], usize); 3] = [("1 against 1", [0, 1, 0, 1], 2), ("2 against 2", [0, 1, 0, 1], 4), ("All for themselves", [0, 1, 2, 3], 4)];
pub const PLASTIC: [i32; 4] = [200, 400, 1000, 5000];
pub const MOST: [usize; 3] = [100, 200, CAP];
pub const WATCHERS: usize = 4;
pub const PLACES: usize = ARMIES + WATCHERS;
pub const HOST: u8 = 0;
pub const LONGEST_NAME: usize = 16;
pub const LONGEST_CHAT: usize = 100;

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
    pub watchers: [Option<Watcher>; WATCHERS],
    pub plastic: usize,
    pub most: usize,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Ask {
    Color,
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
        let seats = std::array::from_fn(|n| Seat { who: [FRIEND, NORMAL, 0, 0][n], joined: n == 0, color: n as u8, team: MODES[0].1[n], spot: n as u8, ..Seat::default() });
        let mut table = Table { seats, watchers: Default::default(), plastic: 1, most: 2 };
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

    pub fn places(&self) -> usize {
        self.people() + self.watchers.iter().filter(|w| w.is_none()).count()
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
        let n = self.spare()?;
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
            Ask::Color => self.paint(place),
            Ask::Team(team) => self.join_team(place, team % ARMIES as u8),
            Ask::Ready(ready) => self.seats[place].ready = ready,
        }
    }

    pub fn arrange(&mut self, mode: usize, shared: bool) {
        let (_, teams, armies) = MODES[mode];
        for n in armies..ARMIES {
            let Some(id) = self.id(n) else { continue };
            match (0..armies).find(|m| !self.person(*m)) {
                Some(m) => self.sit(id, m),
                None => _ = self.watch(n),
            }
        }
        for (n, seat) in self.seats.iter_mut().enumerate() {
            seat.team = teams[n];
            seat.who = match seat.who {
                who if seat.joined => who,
                _ if n >= armies => 0,
                0 if shared => FRIEND,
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
        let mut teams = (0..ARMIES).filter(|n| self.plays(*n)).map(|n| self.seats[n].team);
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
        let mut left = (0..ARMIES as u8).filter(|s| self.starts(*s as usize).is_none()).collect::<Vec<_>>().into_iter();
        let spot = std::array::from_fn(|n| self.spot(n).map_or_else(|| left.next().unwrap_or(0), |s| s as u8));
        Start { ai, team: self.seats.each_ref().map(|s| s.team), spot, plastic: PLASTIC[self.plastic], most: MOST[self.most] }
    }

    pub fn wide(&self) -> bool {
        self.seats.iter().filter(|s| s.who > 0).count() > 2
    }

    pub fn spot(&self, n: usize) -> Option<usize> {
        let seat = self.seats.get(n).filter(|s| s.who > 0)?;
        if self.wide() {
            return Some(seat.spot as usize);
        }
        Some(self.seats.iter().filter(|s| s.who > 0 && s.spot < seat.spot).count())
    }

    pub fn starts(&self, spot: usize) -> Option<usize> {
        (0..ARMIES).find(|n| self.spot(*n) == Some(spot))
    }

    pub fn trade(&mut self, n: usize, spot: usize) {
        let Some(own) = self.spot(n).filter(|s| *s != spot) else { return };
        match self.starts(spot) {
            Some(other) => (self.seats[n].spot, self.seats[other].spot) = (self.seats[other].spot, self.seats[n].spot),
            None if self.wide() => {
                let other = self.seats.iter().position(|s| s.spot as usize == spot).unwrap_or(n);
                (self.seats[n].spot, self.seats[other].spot) = (spot as u8, own as u8);
            }
            None => return,
        }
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
    fn colors_are_never_taken_from_people() {
        let mut table = Table::new("");
        table.seat(1, FRIEND);
        table.welcome(1, "  Sam \n the\u{202e} great, second of that name ");
        table.sit(1, 1);
        assert_eq!(table.seats[1].name, "Sam the great, s");
        table.paint(0);
        assert_eq!(table.colors(), [2, 1, 0, 3]);
        (2..4).for_each(|n| {
            table.seat(n, FRIEND);
            table.welcome(n as u8, "");
            table.sit(n as u8, n);
        });
        table.paint(0);
        assert_eq!(table.colors(), [2, 1, 0, 3]);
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
        table.ask(1, Ask::Color);
        assert!(table.agreed());
        table.ask(1, Ask::Team(0));
        assert!(!table.agreed() && !table.opposed());
        table.arrange(0, false);
        table.ask(1, Ask::Ready(true));
        table.seat(2, 3);
        assert!(!table.agreed());
        table.arrange(1, false);
        assert_eq!(table.start().ai, [Skill::Person, Skill::Person, Skill::Hard, Skill::Normal]);
        table.arrange(0, false);
        assert!(table.person(1) && table.start().armies().eq([0, 1]) && table.mode() == Some(0));
    }

    #[test]
    fn people_watch_until_they_are_put_in() {
        let mut table = Table::new("Al");
        table.seat(1, FRIEND);
        let places: Vec<_> = (1..=5).map(|id| table.welcome(id, ["Sam", "Kit", "Jo", "Bo", "Di"][id as usize - 1])).collect();
        assert_eq!(places, [Some(4), Some(5), Some(6), Some(7), None]);
        assert_eq!((table.people(), table.places(), table.players()), (5, 5, 1));
        table.sit(1, 1);
        assert_eq!((table.people(), table.places(), table.place(1)), (5, 6, Some(1)));
        table.ask(1, Ask::Ready(true));
        table.sit(2, 1);
        assert_eq!((table.place(2), table.place(1), table.title(1).as_str(), table.title(5).as_str()), (Some(1), Some(5), "Kit", "Sam"));
        assert!(!table.agreed());
        table.ask(5, Ask::Color);
        table.ask(1, Ask::Watch);
        assert_eq!((table.place(2), table.seats[1].who, table.seats[1].joined), (Some(4), FRIEND, false));
        table.sit(1, 1);
        table.arrange(1, true);
        assert_eq!((table.seats[2].who, table.seats[3].who), (FRIEND, FRIEND));
        table.sit(2, 3);
        table.arrange(0, true);
        assert_eq!((table.place(2), table.place(HOST), table.place(1)), (Some(4), Some(0), Some(1)));
    }

    #[test]
    fn starting_places_are_traded() {
        let mut table = Table::new("Al");
        assert_eq!(table.start().spot, [0, 1, 2, 3]);
        table.trade(0, 1);
        assert_eq!(table.start().spot, [1, 0, 2, 3]);
        table.arrange(1, false);
        table.trade(0, 3);
        assert_eq!(table.start().spot, [3, 0, 2, 1]);
        table.seat(3, 0);
        table.trade(2, 1);
        assert_eq!((table.start().spot, table.starts(2)), ([3, 0, 1, 2], None));
        table.seat(2, 0);
        assert_eq!((table.start().spot[..2].to_vec(), table.starts(0)), (vec![1, 0], Some(1)));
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
