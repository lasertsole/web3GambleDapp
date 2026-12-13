use super::poker::{get_all_cards, Card};

/// 一副可洗牌、可发牌的扑克牌堆。
#[derive(Debug, Clone)]
pub struct Deck {
    cards: Vec<Card>,
}

impl Deck {
    pub fn new() -> Self {
        Self {
            cards: get_all_cards(),
        }
    }

    /// 使用确定性种子洗牌，便于测试与 commit-reveal。
    pub fn shuffle_with_seed(&mut self, seed: u64) {
        let mut state = seed;
        for i in (1..self.cards.len()).rev() {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let j = (state >> 33) as usize % (i + 1);
            self.cards.swap(i, j);
        }
    }

    pub fn deal(&mut self) -> Option<Card> {
        self.cards.pop()
    }

    pub fn remaining(&self) -> usize {
        self.cards.len()
    }
}

impl Default for Deck {
    fn default() -> Self {
        Self::new()
    }
}
