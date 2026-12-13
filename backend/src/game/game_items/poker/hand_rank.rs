use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};

use super::poker::{Card, Rank};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HandRankCategory {
    HighCard,
    OnePair,
    TwoPair,
    ThreeOfAKind,
    Straight,
    Flush,
    FullHouse,
    FourOfAKind,
    StraightFlush,
    RoyalFlush,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandEvaluation {
    pub category: HandRankCategory,
    pub kickers: Vec<u8>,
}

impl Ord for HandEvaluation {
    fn cmp(&self, other: &Self) -> Ordering {
        self.category
            .cmp(&other.category)
            .then_with(|| self.kickers.cmp(&other.kickers))
    }
}

impl PartialOrd for HandEvaluation {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub fn rank_value(rank: Rank) -> u8 {
    use Rank::*;
    match rank {
        Ace => 14,
        King => 13,
        Queen => 12,
        Jack => 11,
        Ten => 10,
        Nine => 9,
        Eight => 8,
        Seven => 7,
        Six => 6,
        Five => 5,
        Four => 4,
        Three => 3,
        Two => 2,
    }
}

/// 从 7 张牌中枚举 C(7,5)=21 种组合，取最佳 5 张牌型。
pub fn evaluate_7(cards: &[Card]) -> HandEvaluation {
    assert_eq!(cards.len(), 7, "evaluate_7 expects exactly 7 cards");
    let mut best: Option<HandEvaluation> = None;
    for combo in combinations_5(cards.len()) {
        let hand: Vec<Card> = combo.iter().map(|&i| cards[i]).collect();
        let evaluation = evaluate_5(&hand);
        if best.as_ref().is_none_or(|current| evaluation > *current) {
            best = Some(evaluation);
        }
    }
    best.expect("7 cards always produce at least one 5-card hand")
}

pub fn evaluate_5(cards: &[Card]) -> HandEvaluation {
    assert_eq!(cards.len(), 5, "evaluate_5 expects exactly 5 cards");

    let ranks: Vec<u8> = cards.iter().map(|card| rank_value(card.rank)).collect();
    let is_flush = cards.iter().all(|card| card.suit == cards[0].suit);

    let unique: BTreeSet<u8> = ranks.iter().copied().collect();
    let straight_high = if unique.len() == 5 {
        let desc: Vec<u8> = unique.iter().rev().copied().collect();
        if desc.windows(2).all(|pair| pair[0] == pair[1] + 1) {
            Some(desc[0])
        } else if desc == vec![14, 5, 4, 3, 2] {
            Some(5)
        } else {
            None
        }
    } else {
        None
    };

    let mut counts: HashMap<u8, usize> = HashMap::new();
    for rank in &ranks {
        *counts.entry(*rank).or_insert(0) += 1;
    }

    let mut by_count: Vec<(usize, u8)> = counts
        .into_iter()
        .map(|(rank, count)| (count, rank))
        .collect();
    by_count.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));

    let desc_ranks = |values: &[u8]| {
        let mut sorted = values.to_vec();
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        sorted
    };

    if let Some(high) = straight_high {
        if is_flush {
            let category = if high == 14 {
                HandRankCategory::RoyalFlush
            } else {
                HandRankCategory::StraightFlush
            };
            return HandEvaluation {
                category,
                kickers: vec![high],
            };
        }
        return HandEvaluation {
            category: HandRankCategory::Straight,
            kickers: vec![high],
        };
    }

    if by_count[0].0 == 4 {
        let four = by_count[0].1;
        let kicker = by_count[1].1;
        return HandEvaluation {
            category: HandRankCategory::FourOfAKind,
            kickers: vec![four, kicker],
        };
    }

    if by_count[0].0 == 3 && by_count[1].0 == 2 {
        return HandEvaluation {
            category: HandRankCategory::FullHouse,
            kickers: vec![by_count[0].1, by_count[1].1],
        };
    }

    if is_flush {
        return HandEvaluation {
            category: HandRankCategory::Flush,
            kickers: desc_ranks(&ranks),
        };
    }

    if by_count[0].0 == 3 {
        let trips = by_count[0].1;
        let mut kickers = vec![trips];
        kickers.extend(by_count[1..].iter().map(|(_, rank)| *rank));
        return HandEvaluation {
            category: HandRankCategory::ThreeOfAKind,
            kickers,
        };
    }

    if by_count[0].0 == 2 && by_count[1].0 == 2 {
        let high_pair = by_count[0].1.max(by_count[1].1);
        let low_pair = by_count[0].1.min(by_count[1].1);
        let kicker = by_count[2].1;
        return HandEvaluation {
            category: HandRankCategory::TwoPair,
            kickers: vec![high_pair, low_pair, kicker],
        };
    }

    if by_count[0].0 == 2 {
        let pair = by_count[0].1;
        let mut kickers = vec![pair];
        kickers.extend(by_count[1..].iter().map(|(_, rank)| *rank));
        return HandEvaluation {
            category: HandRankCategory::OnePair,
            kickers,
        };
    }

    HandEvaluation {
        category: HandRankCategory::HighCard,
        kickers: desc_ranks(&ranks),
    }
}

fn combinations_5(n: usize) -> Vec<[usize; 5]> {
    assert_eq!(n, 7, "combinations_5 currently supports 7 cards only");
    let mut out = Vec::with_capacity(21);
    for a in 0..n - 4 {
        for b in a + 1..n - 3 {
            for c in b + 1..n - 2 {
                for d in c + 1..n - 1 {
                    for e in d + 1..n {
                        out.push([a, b, c, d, e]);
                    }
                }
            }
        }
    }
    out
}
