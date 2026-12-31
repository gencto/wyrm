//! What a transport keeps for [`Driver::take_outcomes`](crate::Driver::take_outcomes).

use crate::{Counter, Outcome};
use std::collections::VecDeque;

/// The requests kept at most; the oldest go first. One operation sends fewer; a server, whose
/// requests are its clients', may have more between two operations.
const MAX_REQUESTS: usize = 65_536;

/// The outcomes since the framework last took them (`std::mem::take`). A request has an entry of
/// its own, at most 65 536 of them. The events of one counter are one entry together, however
/// many they are, and a driver has a counter for each name of its set. So a driver may count each
/// message it drops, and what it keeps does not grow with what a peer sends.
#[derive(Debug, Default)]
pub struct Outcomes {
    counts: Vec<(Counter, u32)>,
    requests: VecDeque<Outcome>,
    lost: u32,
}

impl Outcomes {
    pub fn push(&mut self, o: Outcome) {
        let Outcome::Count(counter, n) = o else {
            if self.requests.len() >= MAX_REQUESTS {
                self.requests.pop_front();
                self.lost = self.lost.saturating_add(1);
            }
            self.requests.push_back(o);
            return;
        };
        match self.counts.iter_mut().find(|(c, _)| *c == counter) {
            Some((_, all)) => *all = all.saturating_add(n),
            None => self.counts.push((counter, n)),
        }
    }

    /// The outcomes of `others` after these.
    pub fn append(&mut self, others: Outcomes) {
        self.lost = self.lost.saturating_add(others.lost);
        others.into_iter().for_each(|o| self.push(o));
    }

    /// The counters, then the requests in their order: a component tells the first
    /// [`MAX_OUTCOMES`](crate::wire::MAX_OUTCOMES) of a long list, and the counters are few.
    pub fn iter(&self) -> impl Iterator<Item = Outcome> + '_ {
        let counts = self.counts.iter().map(|(c, n)| Outcome::Count(*c, *n));
        counts.chain(self.requests.iter().copied())
    }

    /// The requests that are no longer here, since newer ones took their place.
    pub fn lost(&self) -> u32 {
        self.lost
    }

    pub fn len(&self) -> usize {
        self.counts.len() + self.requests.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl IntoIterator for Outcomes {
    type Item = Outcome;
    type IntoIter = std::iter::Chain<
        std::vec::IntoIter<Outcome>,
        std::collections::vec_deque::IntoIter<Outcome>,
    >;

    /// As [`Outcomes::iter`].
    fn into_iter(self) -> Self::IntoIter {
        let counts: Vec<Outcome> = self
            .counts
            .into_iter()
            .map(|(c, n)| Outcome::Count(c, n))
            .collect();
        counts.into_iter().chain(self.requests)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    wyrm_core::name_enum! {
        enum Diag as "test counter" without codec { Late => "late", Other => "other" }
    }

    #[test]
    fn events_of_a_counter_are_one_entry() {
        let mut o = Outcomes::default();
        for _ in 0..1_000_000 {
            o.push(Outcome::count(Diag::Late));
        }
        o.push(Outcome::Timeout);
        o.push(Outcome::count(Diag::Other));
        o.push(Outcome::Error);
        assert!(o.counts.capacity() < 16);
        let mut more = Outcomes::default();
        more.push(Outcome::count_n(Diag::Other, u32::MAX));
        more.push(Outcome::Timeout);
        o.append(more);
        assert_eq!(o.len(), 5);
        let all: Vec<Outcome> = o.iter().collect();
        assert_eq!(
            all,
            [
                Outcome::count_n(Diag::Late, 1_000_000),
                Outcome::count_n(Diag::Other, u32::MAX),
                Outcome::Timeout,
                Outcome::Error,
                Outcome::Timeout,
            ]
        );
        assert_eq!(o.into_iter().collect::<Vec<_>>(), all);
    }

    #[test]
    fn the_newest_requests_stay() {
        let mut o = Outcomes::default();
        o.push(Outcome::count(Diag::Late));
        for _ in 0..MAX_REQUESTS {
            o.push(Outcome::Timeout);
        }
        o.push(Outcome::Error);
        assert_eq!(o.len(), MAX_REQUESTS + 1);
        assert_eq!(o.lost(), 1);
        let mut all = Outcomes::default();
        all.append(std::mem::take(&mut o));
        assert_eq!((all.lost(), o.lost()), (1, 0));
        let o = all;
        assert_eq!(o.iter().last(), Some(Outcome::Error));
        assert_eq!(o.iter().next(), Some(Outcome::count(Diag::Late)));
    }
}
