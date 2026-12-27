//! What is bought again and again: how often, worked out from the days it was
//! bought or set by hand, and what is probably running out by now.

use mahlzeiten_core::dates::{add_days, days_between};
use spaces_core::lang::tr;
use spaces_core::trf;

use crate::edits::article_mut;
use crate::model::{Article, ShoppingList};

/// How many days an article remembers it was bought on.
pub const MAX_DATES: usize = 8;
/// [`Article::every`] for «do not remind».
pub const NEVER: u32 = 0;
/// The rhythms to choose from, in days.
pub const RHYTHMS: [u32; 6] = [7, 14, 21, 30, 60, 90];

/// Something bought regularly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Regular {
    pub name: String,
    /// Every so many days.
    pub days: i64,
    /// The day it was bought last; None if that was not since it was set by hand.
    pub last: Option<String>,
}

impl Article {
    /// Notes that it was bought on this day.
    pub(crate) fn bought_on(&mut self, today: &str) {
        self.bought += 1;
        self.later = None;
        self.dates.push(today.to_owned());
        self.dates.sort();
        self.dates.dedup();
        let too_many = self.dates.len().saturating_sub(MAX_DATES);
        self.dates.drain(..too_many);
    }

    /// The rhythm the days show: None before it was bought three times, or if
    /// the times between are too different.
    pub fn found_rhythm(&self) -> Option<i64> {
        let mut gaps: Vec<i64> = self.dates.windows(2).map(|d| days_between(&d[0], &d[1])).collect();
        if gaps.len() < 2 {
            return None;
        }
        gaps.sort_unstable();
        let middle = (gaps[(gaps.len() - 1) / 2] + gaps[gaps.len() / 2] + 1) / 2;
        // One holiday in between does not matter.
        let near = gaps.iter().filter(|gap| 2 * (*gap - middle).abs() <= middle).count();
        (3 * near >= 2 * gaps.len()).then_some(middle)
    }

    /// Every how many days it is bought: as set by hand, else as found.
    pub fn rhythm(&self) -> Option<i64> {
        match self.every {
            Some(NEVER) => None,
            Some(days) => Some(i64::from(days)),
            None => self.found_rhythm(),
        }
    }

    fn is_due(&self, today: &str) -> bool {
        let (Some(days), Some(last)) = (self.rhythm(), self.dates.last()) else { return false };
        if self.later.as_deref().is_some_and(|later| today < later) {
            return false;
        }
        let since = days_between(last, today);
        // A bit early: better before it is empty. Long overdue means nobody buys it any more.
        since + (days / 7).clamp(1, 3) >= days && (self.every.is_some() || since <= 3 * days)
    }
}

/// Everything with a rhythm, by name.
pub fn regulars(list: &ShoppingList) -> Vec<Regular> {
    let mut found: Vec<Regular> = list
        .articles
        .iter()
        .filter_map(|a| Some(Regular { name: a.name.clone(), days: a.rhythm()?, last: a.dates.last().cloned() }))
        .collect();
    found.sort_by_key(|r| r.name.to_lowercase());
    found
}

/// What is probably running out and is neither on the list nor in the cart, the most overdue first.
pub fn running_out(list: &ShoppingList, today: &str, limit: usize) -> Vec<String> {
    let mut due: Vec<(i64, &Article)> = list
        .articles
        .iter()
        .filter(|a| a.is_due(today) && !list.has(&a.name))
        .filter_map(|a| Some((days_between(a.dates.last()?, today) * 100 / a.rhythm()?.max(1), a)))
        .collect();
    due.sort_by_key(|(overdue, _)| std::cmp::Reverse(*overdue));
    due.into_iter().take(limit).map(|(_, a)| a.name.clone()).collect()
}

/// There is still enough: asks again after about a third of the rhythm.
pub fn still_enough(list: &mut ShoppingList, name: &str, today: &str) {
    let article = article_mut(list, name);
    let days = article.rhythm().unwrap_or(7);
    article.later = Some(add_days(today, (days / 3).clamp(2, 14)));
}

/// Sets how often it is bought: None works it out, [`NEVER`] never reminds.
pub fn set_rhythm(list: &mut ShoppingList, name: &str, every: Option<u32>) {
    if list.article(name).and_then(|a| a.every) != every {
        let article = article_mut(list, name);
        article.every = every;
        article.later = None;
    }
}

/// «alle 2 Wochen»
pub fn rhythm_text(days: i64) -> String {
    let every = |n: i64, one: &str, many: &str| {
        if n <= 1 { one.to_owned() } else { trf!("alle {n} {many}", "every {n} {many}") }
    };
    match days {
        ..=5 => every(days, tr("jeden Tag", "every day"), tr("Tage", "Days")),
        6..=25 => every((days + 3) / 7, tr("jede Woche", "every week"), tr("Wochen", "weeks")),
        _ => every((days + 15) / 30, tr("jeden Monat", "every month"), tr("Monate", "months")),
    }
}
