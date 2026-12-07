# Phase 2 — 德州扑克规则实现

> 目标：填充 `texas_holdem_poker.rs`，让框架跑一局真正的多回合扑克（4 轮下注：翻牌前/翻牌/转牌/河牌）。
> 前置：Phase 1 已完成 Arc 重构，`Game` 状态机能跑通一局。
> 预计工时：3–5 天。

---

## 2.1 引入依赖

`backend/Cargo.toml`（Phase 0 时是空 `[dependencies]`）：
```toml
[dependencies]
rand = "0.8"
```

> 后端目前不需要 serde/tokio（那是 Phase 3）。Phase 2 只加 `rand`，用来正式洗牌，替换 Phase 1 的 LCG 占位。

---

## 2.2 模块结构

```
backend/src/game/game_items/poker/
├── mod.rs
├── poker.rs              # 已有：Card/Suit/Rank/get_all_cards
├── deck.rs               # 新增：Deck（洗牌、发牌）
└── hand_rank.rs          # 新增：7张牌取最佳5张的牌型评估
```

`backend/src/game/game_items/poker/mod.rs`：
```rust
pub mod poker;
pub mod deck;
pub mod hand_rank;
pub use poker::*;
```

---

## 2.3 `deck.rs` — 牌堆

```rust
use rand::seq::SliceRandom;
use rand::Rng;
use super::poker::{Card, Suit, Rank, get_all_cards};

pub struct Deck {
    cards: Vec<Card>,
}

impl Deck {
    /// 新建一副完整 52 张牌
    pub fn new() -> Self {
        let mut cards = get_all_cards();
        Self { cards }
    }

    /// 洗牌（Fisher-Yates）
    pub fn shuffle(&mut self, rng: &mut impl Rng) {
        self.cards.shuffle(rng);
    }

    /// 发一张牌
    pub fn deal(&mut self) -> Option<Card> {
        self.cards.pop()
    }

    /// 剩余牌数
    pub fn remaining(&self) -> usize { self.cards.len() }
}
```

---

## 2.4 `hand_rank.rs` — 牌型评估

德州扑克牌型（从低到高）：
1. HighCard（高牌）
2. OnePair（一对）
3. TwoPair（两对）
4. ThreeOfAKind（三条）
5. Straight（顺子）
6. Flush（同花）
7. FullHouse（葫芦）
8. FourOfAKind（四条）
9. StraightFlush（同花顺）
10. RoyalFlush（皇家同花顺，本质是 A 高的同花顺）

```rust
use std::cmp::Ordering;
use super::poker::{Card, Suit, Rank};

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
    StraightFlush,    // 包含皇家同花顺（用 kickers 区分）
}

/// 评估结果：可比较（先比 category，再比 kickers）
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandEvaluation {
    pub category: HandRankCategory,
    pub kickers: Vec<u8>,   // 从高到低的判别点数，用于 tie-break
}

impl Ord for HandEvaluation {
    fn cmp(&self, other: &Self) -> Ordering {
        self.category.cmp(&other.category)
            .then(self.kickers.cmp(&other.kickers))
    }
}
impl PartialOrd for HandEvaluation { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }

/// 从 7 张牌里取最佳 5 张组合
pub fn evaluate_7(cards: &[Card]) -> HandEvaluation {
    // 枚举 C(7,5)=21 种组合，逐个评估取最大
    use itertools_lite::combinations; // 或手写 21 组索引
    let mut best: Option<HandEvaluation> = None;
    for combo in combinations_5(cards.len()) {
        let hand: Vec<Card> = combo.iter().map(|&i| cards[i]).collect();
        let ev = evaluate_5(&hand);
        match &best {
            None => best = Some(ev),
            Some(b) => if ev > *b { best = Some(ev); }
        }
    }
    best.unwrap()
}

/// 评估 5 张牌
pub fn evaluate_5(cards: &[Card]) -> HandEvaluation { ... }

pub fn rank_value(r: Rank) -> u8 { /* 同 Phase 1 */ }
```

> `combinations_5` 可以手写（7 选 5 只有 21 组，硬编码索引数组最快），不引入 `itertools`。示例：
> ```rust
> fn combinations_5(n: usize) -> Vec<[usize; 5]> {
>     // 仅支持 n==7
>     let mut out = Vec::new();
>     for a in 0..n-4 { for b in a+1..n-3 { for c in b+1..n-2 {
>         for d in c+1..n-1 { for e in d+1..n {
>             out.push([a,b,c,d,e]);
>         }}}}
>     out
> }
> ```

---

## 2.5 `texas_holdem_poker.rs` — 规则实现

文件：`backend/src/game/game_projects/texas_holdem_poker.rs`（当前 3 行空桩）

游戏上下文（`game_context` HashMap）里存：
- `"deck"`: `Arc<Mutex<Deck>>` — 牌堆
- `"community"`: `Vec<Card>` — 公共牌（翻牌3+转牌1+河牌1）
- `"hands"`: `HashMap<player_id, Vec<Card>>` — 各玩家底牌
- `"pot"`: `u32` — 底池
- `"bets_round"`: `HashMap<player_id, u32>` — 本轮已下注
- `"round"`: `BettingRound` — 当前下注轮

```rust
use std::sync::{Arc, Mutex};
use std::collections::HashMap;
use std::any::Any;
use rand::rngs::StdRng;
use rand::SeedableRng;

use crate::game::game_rule::{GameRule, GameCB, PlayersCB, CompareCB};
use crate::game::game_item::GameItem;
use crate::game::game::GameState;
use crate::game::player::Player;
use crate::game::game_items::poker::deck::Deck;
use crate::game::game_items::poker::poker::Card;
use crate::game::game_items::poker::hand_rank::evaluate_7;

#[derive(Debug, Clone, Copy)]
enum BettingRound { PreFlop, Flop, Turn, River, Showdown }

pub fn build_texas_holdem_rule() -> Arc<GameRule> {
    let game_start: GameCB = Arc::new(|players, _items, ctx| {
        let mut rng = StdRng::from_entropy();
        let mut deck = Deck::new();
        deck.shuffle(&mut rng);

        // 每人发 2 张底牌
        let mut hands = HashMap::new();
        for p in players.lock().unwrap().iter() {
            let h = vec![deck.deal().unwrap(), deck.deal().unwrap()];
            hands.insert(Arc::as_ptr(p) as usize, h);
        }
        let mut g = ctx.lock().unwrap();
        g.insert("deck".into(), Arc::new(Mutex::new(deck)) as Arc<dyn Any+Send+Sync>);
        g.insert("community".into(), Arc::new(Mutex::new(Vec::<Card>::new())) as Arc<dyn Any+Send+Sync>);
        g.insert("hands".into(), Arc::new(Mutex::new(hands)) as Arc<dyn Any+Send+Sync>);
        g.insert("pot".into(), Arc::new(Mutex::new(0u32)) as Arc<dyn Any+Send+Sync>);
        g.insert("round".into(), Arc::new(Mutex::new(BettingRound::PreFlop)) as Arc<dyn Any+Send+Sync>);
    });

    // game_progress = 推进到下一轮（翻牌→转牌→河牌→摊牌）
    let game_progress: GameCB = Arc::new(|players, _items, ctx| {
        let g = ctx.lock().unwrap();
        let round = g.get("round").unwrap().downcast_ref::<Arc<Mutex<BettingRound>>>().unwrap().clone();
        let deck   = g.get("deck").unwrap().downcast_ref::<Arc<Mutex<Deck>>>().unwrap().clone();
        let community = g.get("community").unwrap().downcast_ref::<Arc<Mutex<Vec<Card>>>>().unwrap().clone();
        drop(g);

        let mut r = round.lock().unwrap();
        let mut d = deck.lock().unwrap();
        let mut c = community.lock().unwrap();
        match *r {
            BettingRound::PreFlop => { c.push(d.deal().unwrap()); c.push(d.deal().unwrap()); c.push(d.deal().unwrap()); *r = BettingRound::Flop; }
            BettingRound::Flop    => { c.push(d.deal().unwrap()); *r = BettingRound::Turn; }
            BettingRound::Turn    => { c.push(d.deal().unwrap()); *r = BettingRound::River; }
            BettingRound::River   => { *r = BettingRound::Showdown; }
            BettingRound::Showdown=> {}
        }
    });

    // game_finish = 摊牌比较，分底池
    let game_finish: GameCB = Arc::new(|players, _items, ctx| {
        let g = ctx.lock().unwrap();
        let hands = g.get("hands").unwrap().downcast_ref::<Arc<Mutex<HashMap<usize, Vec<Card>>>>>().unwrap().clone();
        let community = g.get("community").unwrap().downcast_ref::<Arc<Mutex<Vec<Card>>>>().unwrap().clone();
        let pot = g.get("pot").unwrap().downcast_ref::<Arc<Mutex<u32>>>().unwrap().clone();
        drop(g);

        let c = community.lock().unwrap();
        let h = hands.lock().unwrap();
        let players = players.lock().unwrap();

        // 每个未弃牌玩家用 7 张牌评估
        let mut evals: Vec<(Arc<Player>, HandEvaluation)> = players.iter()
            .filter_map(|p| {
                let pid = Arc::as_ptr(p) as usize;
                h.get(&pid).map(|hand| {
                    let mut seven = hand.clone();
                    seven.extend(c.iter().cloned());
                    (p.clone(), evaluate_7(&seven))
                })
            }).collect();
        evals.sort_by(|a, b| b.1.cmp(&a.1));

        let winners: Vec<_> = evals.iter().take_while(|w| w.1 == evals[0].1).collect();
        let share = *pot.lock().unwrap() / winners.len() as u32;
        for (p, _) in &winners {
            *p.token.lock().unwrap() += share;
        }
    });

    let compare: CompareCB = Arc::new(|a, _b, ctx| {
        // 比较两组 GameItem（牌），返回 true 表示 a 更大
        // 比大小游戏里未用，德州扑克也走 evaluate_7，这里仅占位
        true
    });

    let noop: GameCB = Arc::new(|_,_,_|{});
    let noop_p: PlayersCB = Arc::new(|_,_,_,_,_|{});

    GameRule::new(
        compare, noop.clone(), game_start, game_progress,
        noop.clone(), noop.clone(), game_finish, noop.clone(), noop.clone(),
        None, None,
        noop_p.clone(), noop_p.clone(), noop_p.clone(),
        None, None,
    ).unwrap()
}
```

> 下注动作（fold/call/raise）不属于 `GameRule` 回调，而是玩家主动行为，由 Phase 3 的 HTTP/WS handler 触发，调 `Game` 上的新方法。Phase 2 先在 `Game` 上加一个 `player_action` 占位方法：
> ```rust
> pub fn player_action(&mut self, _player: Arc<Player>, _action: Action) { /* Phase 3 填充 */ }
> ```
> 并定义 `Action` enum（`Fold/Call/Raise(u32)`）。

注册到 `game_projects/mod.rs`（已有 `pub mod texas_holdem_poker;`，无需改）。

---

## 2.6 测试

`backend/tests/texas_holdem.rs`：

```rust
#[test]
fn straight_beats_pair() {
    let straight = vec![ /* 2,3,4,5,6 不同花 */ ];
    let pair     = vec![ /* A,A,K,Q,J */ ];
    assert!(evaluate_5(&straight) > evaluate_5(&pair));
}

#[test]
fn royal_flush_is_top() {
    let rf = vec![ /* A,K,Q,J,10 同花 */ ];
    let sf = vec![ /* 9,10,J,Q,K 同花 */ ];
    assert!(evaluate_5(&rf) > evaluate_5(&sf));
}

#[test]
fn best_of_7_picks_straight_flush() {
    // 7 张牌里藏一个同花顺，确保 evaluate_7 找到它
}

#[test]
fn full_game_one_winner_sweeps_pot() {
    // 构造 4 个玩家，跑完 game_start→4×game_progress→game_finish
    // 断言：唯一赢家 token 增加 == 初始底池
}
```

---

## 2.7 验证 main 跑一局

`backend/src/main.rs` 改为跑德州扑克（保留比大小作为子命令或注释）：
```rust
let rule = build_texas_holdem_rule();
let mut game = Game::new(game_items, rule);
game.player_join(vec![p1, p2, p3, p4]);
game.game_start();
for _ in 0..4 { game.game_progress(); }   // PreFlop→Flop→Turn→River→Showdown
game.game_finish();
// 打印公共牌 + 每个玩家底牌 + 赢家
```

---

## 验收清单

- [ ] `cargo test` 全绿（含牌型评估 ≥10 个用例）
- [ ] `cargo run` 跑 4 人桌一局，输出：每轮公共牌、各玩家底牌、赢家牌型、筹码变动
- [ ] 手动构造"皇家同花顺 vs 四条"测试，断言前者胜
- [ ] 跑 3 次，公共牌与赢家会变化（证明洗牌有效）

跑通后进入 [Phase 3](phase-3-network-api.md)。
