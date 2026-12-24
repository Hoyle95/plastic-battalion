use std::collections::BTreeMap;

const KEPT: u64 = 30;

#[derive(Default, Clone, PartialEq, Debug)]
pub struct Tally {
    all: u64,
    days: BTreeMap<u64, u64>,
}

impl Tally {
    pub fn read(text: &str) -> Option<Tally> {
        let mut tally = Tally::default();
        for line in text.lines() {
            let (name, count) = line.split_once(' ')?;
            let count = count.parse().ok()?;
            if name == "all" {
                tally.all = count;
            } else {
                tally.days.insert(name.parse().ok()?, count);
            }
        }
        (tally.all >= tally.days.values().sum()).then_some(tally)
    }

    pub fn write(&self) -> String {
        let days: String = self.days.iter().map(|(day, count)| format!("{day} {count}\n")).collect();
        format!("all {}\n{days}", self.all)
    }

    pub fn add(&mut self, day: u64, count: u64) {
        self.all += count;
        *self.days.entry(day).or_default() += count;
        self.days.retain(|d, _| *d + KEPT > day);
    }

    pub fn sums(&self, day: u64) -> [u64; 4] {
        let last = |days: u64| self.days.iter().filter(|d| *d.0 + days > day).map(|d| d.1).sum();
        [last(1), last(7), last(KEPT), self.all]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_added_up_and_let_go() {
        let mut t = Tally::default();
        for (day, count) in [(100, 5), (123, 2), (124, 3), (129, 1), (130, 4)] {
            t.add(day, count);
        }
        assert_eq!(t.sums(130), [4, 8, 10, 15]);
        assert_eq!(t.sums(131), [0, 5, 10, 15]);
        assert_eq!(Tally::read(&t.write()), Some(t.clone()));
        assert_eq!(t.write().lines().count(), 5);
        assert!(["all", "all x", "all 1\n5 9", "junk 5 5"].iter().all(|j| Tally::read(j).is_none()));
        assert_eq!(Tally::read(""), Some(Tally::default()));
    }
}
