# Phase 1 — 第一个真实可运行的游戏：比大小

> 目标：用现有 `Game` 状态机 + `GameRule` 回调框架，端到端跑完一局最简单的博彩游戏，证明骨架能真正驱动逻辑。
> 选"比大小"而非直接上德州扑克：逻辑足够简单（一张牌定胜负），注意力放在"接通框架"上。
> 预计工时：1.5–2 天。
> **这是硬检查点**：跑不通就先重构架构，不要进 Phase 2。

---

## 1.1 核心重构：消除 `'static mut` 反模式

当前 `Game::new` 签名要求 `game_rule: &'static mut GameRule`，`Player` 要求 `user: &'static User`、`game_item: &'static Vec<...>`。`'static mut` 在 main 里基本无法安全构造。**全部改成 `Arc`**。

### 改动 1：`game_rule.rs` — 字段无需变，使用方式不变

`GameRule` 字段已经都是 `Arc<dyn Fn>`，本身就是不可变共享。只需把持有方从 `&'static mut` 改成 `Arc<GameRule>`。

### 改动 2：`game.rs` — `Game` 字段与构造函数

文件：`backend/src/game/game.rs`

```rust
// 改前
pub struct Game {
    ...
    game_rule: &'static mut GameRule,
    ...
}
impl Game {
    pub fn new(game_item, game_rule: &'static mut GameRule) -> Self { ... }
}
```

改为：
```rust
use std::sync::Arc;

pub struct Game {
    current_players: Arc<Mutex<Vec<Arc<Player>>>>,
    current_action_players: Arc<Mutex<Vec<Arc<Player>>>>,
    game_item: Arc<Mutex<Vec<Arc<dyn GameItem>>>>,
    game_rule: Arc<GameRule>,                              // ← 改这里
    game_state: Arc<Mutex<GameState>>,
    game_context: Arc<Mutex<HashMap<String, Arc<dyn Any + Send + Sync>>>>,
    game_timer_for_whole: Mutex<Option<Timer<Tuple>>>,
    game_timer_for_players: Mutex<Option<Timer<Tuple>>>,
}

impl Game {
    pub fn new(
        game_item: Arc<Mutex<Vec<Arc<dyn GameItem>>>>,
        game_rule: Arc<GameRule>,                         // ← 改这里
    ) -> Self {
        Game {
            current_players: Arc::new(Mutex::new(Vec::new())),
            current_action_players: Arc::new(Mutex::new(Vec::new())),
            game_item,
            game_rule,
            game_state: Arc::new(Mutex::new(GameState::NotStarted)),
            game_context: Arc::new(Mutex::new(HashMap::new())),
            game_timer_for_whole: Mutex::new(None),
            game_timer_for_players: Mutex::new(None),
        }
    }
    // init() / 各状态机方法里 self.game_rule.xxx 的调用无需改动
    // （Arc<GameRule> 自动 deref 到 GameRule，字段访问照旧）
}
```

> `init()` 里 `self.game_rule.game_timeout.clone()` 等照旧工作。

### 改动 3：`player.rs` — `Player` 字段改 `Arc`

文件：`backend/src/game/player.rs`

```rust
use std::sync::Arc;

pub struct Player {
    target_game: GameProject,
    player_role: PlayerRole,
    user: Arc<User>,                                       // ← &'static User → Arc<User>
    game_item: Arc<Vec<Arc<dyn GameItem>>>,                // ← &'static Vec → Arc<Vec<Arc<...>>>
    token: u16,
}

impl Player {
    pub fn new(
        target_game: GameProject,
        player_role: PlayerRole,
        user: Arc<User>,
        game_item: Arc<Vec<Arc<dyn GameItem>>>,
        token: u16,
    ) -> Self {
        Player { target_game, player_role, user, game_item, token }
    }
}
```

`Hash`/`PartialEq` 实现调整：
```rust
impl Hash for Player {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.user).hash(state);   // 按指针地址判同一用户
    }
}
impl PartialEq for Player {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.user, &other.user)
    }
}
impl Eq for Player {}
```

> `token` 字段要可变（结算时改）。两种做法：
> - 简单：`token: Arc<Mutex<u16>>`
> - 进阶：把 token 结算结果放进 `game_context`，Player 保持不可变。
> Phase 1 用 `Arc<Mutex<u16>>` 最直接：
> ```rust
> token: Arc<Mutex<u16>>,
> pub fn token(&self) -> u16 { *self.token.lock().unwrap() }
> ```

### 改动 4：`game/mod.rs` — 开放 `game_tokens`

```rust
pub mod game_tokens;   // 改前是 mod game_tokens;
```

---

## 1.2 实现比大小规则

新建文件：`backend/src/game/game_projects/compare_high.rs`

游戏规则：
- 2 名参与者（1 Player + 1 Dealer）。
- 各质押 10 筹码（构造 Player 时 `token: 10`）。
- `game_start`：洗一副完整牌，发 2 张到 `game_items`（index 0 = 玩家，index 1 = 庄家）。
- `game_progress`：比较两张牌 `Rank`，把赢家 Player 的 Arc 存进 `game_context["winner"]`。
- `game_finish`：赢家 `token += 10`，输家 `token -= 10`（赢家拿走对方质押）。
- `compare` 回调：比 `Vec<&dyn GameItem>` 第一张牌的 Rank（用于框架内部，比大小游戏里 `game_progress` 直接比即可）。

```rust
use std::sync::{Arc, Mutex};
use std::collections::HashMap;
use std::any::Any;

use crate::game::game_rule::{GameRule, CompareCB, GameCB, PlayersCB, GameRuleError};
use crate::game::game_item::GameItem;
use crate::game::game_state::GameState;   // 若 GameState 在 game.rs 里，调整路径
use crate::game::player::Player;
use crate::game::game_items::poker::poker::{Card, Rank, get_all_cards};

pub fn build_compare_high_rule() -> Arc<GameRule> {
    let compare: CompareCB = Arc::new(|a, _b, _ctx| {
        // 比大小游戏只用 a[0]；这里返回 a 非空即可（占位）
        !a.is_empty()
    });

    let game_start: GameCB = Arc::new(|_players, game_items, ctx| {
        // 洗牌（Phase 1 用简单 shuffle，不引入 rand：用 SystemTime 做种子）
        let mut deck = get_all_cards();
        seed_shuffle(&mut deck);

        // 发两张牌进 game_items
        let mut items = game_items.lock().unwrap();
        items.push(Arc::new(deck.remove(0)) as Arc<dyn GameItem>);
        items.push(Arc::new(deck.remove(0)) as Arc<dyn GameItem>);

        // 把剩余牌存进 ctx 供后续用（比大小其实用不到，留作扩展）
        ctx.lock().unwrap().insert(
            "deck".to_string(),
            Arc::new(deck) as Arc<dyn Any + Send + Sync>,
        );
    });

    let game_progress: GameCB = Arc::new(|players, game_items, ctx| {
        let items = game_items.lock().unwrap();
        // 取两张牌的 Rank
        let p0 = items[0].as_any().downcast_ref::<Card>().unwrap().rank;
        let p1 = items[1].as_any().downcast_ref::<Card>().unwrap().rank;

        // 注意：items[0] 对应"先加入的玩家"，但比大小游戏简化为：
        // index 0 = 玩家（Player），index 1 = 庄家（Dealer）
        let winner_idx = if rank_value(p0) >= rank_value(p1) { 0 } else { 1 };

        let players = players.lock().unwrap();
        let winner: Arc<Player> = players[winner_idx].clone();
        ctx.lock().unwrap().insert(
            "winner".to_string(),
            Arc::new(winner) as Arc<dyn Any + Send + Sync>,
        );
    });

    let game_finish: GameCB = Arc::new(|players, _game_items, ctx| {
        let winner = {
            let g = ctx.lock().unwrap();
            g.get("winner").unwrap()
                .clone()
                .downcast::<Player>().unwrap()
        };
        // 赢家 +10，其余 -10
        let players = players.lock().unwrap();
        for p in players.iter() {
            let mut t = p.token.lock().unwrap();
            if Arc::ptr_eq(p, &winner) { *t += 10; }
            else { *t = t.saturating_sub(10); }
        }
    });

    // 其余回调最小实现
    let noop: GameCB = Arc::new(|_, _, _| {});
    let noop_players: PlayersCB = Arc::new(|_, _, _, _, _| {});

    GameRule::new(
        compare, noop.clone(), game_start, game_progress,
        noop.clone(), noop.clone(), game_finish, noop.clone(), noop.clone(),
        None, None,                       // 比大小不要计时器
        noop_players.clone(), noop_players.clone(), noop_players.clone(),
        None, None,
    ).expect("rule ok")
}

fn rank_value(r: Rank) -> u8 {
    use Rank::*;
    match r {
        Ace => 14, Two => 2, Three => 3, Four => 4, Five => 5, Six => 6,
        Seven => 7, Eight => 8, Nine => 9, Ten => 10, Jack => 11,
        Queen => 12, King => 13,
    }
}

// 简易洗牌：用系统时间做种子，Fisher-Yates
fn seed_shuffle(deck: &mut Vec<Card>) {
    use std::time::{SystemTime, UNIX_EPOCH};
    let mut seed = SystemTime::now()
        .duration_since(UNIX_EPOCH).unwrap().as_nanos() as u64;
    for i in (1..deck.len()).rev() {
        // LCG 伪随机
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let j = (seed >> 33) as usize % (i + 1);
        deck.swap(i, j);
    }
}
```

> `as_any()` 需要 `GameItem` trait 提供。当前 `game_item.rs`：
> ```rust
> pub trait GameItem: Debug + Any + Send + Sync {}
> ```
> 因为 `GameItem: Any`，可直接 `item.as_any()`（`Any` 自带 `as_any`）。若编译器找不到，给 trait 加一个便捷方法：
> ```rust
> pub trait GameItem: Debug + Any + Send + Sync {
>     fn as_any(&self) -> &dyn Any { self }
> }
> ```

注册到 `game_projects/mod.rs`：
```rust
pub mod texas_holdem_poker;
pub mod game_project;
pub mod compare_high;          // ← 新增
```

---

## 1.3 改写 `main.rs` 跑一局

文件：`backend/src/main.rs`

```rust
mod user;
mod game;
mod timer;
mod event;

use std::sync::{Arc, Mutex};

use game::game::Game;
use game::game_item::GameItem;
use game::game_projects::compare_high::build_compare_high_rule;
use game::game_projects::game_project::GameProject;
use game::game_items::poker::poker::{Card, get_all_cards};
use game::player::{Player, PlayerRole};
use user::user::User;

fn main() {
    // 烟雾测试：打印牌组
    println!("deck sample: {:?}", get_all_cards().first());

    // 构造两个用户
    let alice = Arc::new(User::new(1, "Alice".into(), 100));
    let bob   = Arc::new(User::new(2, "Bob".into(), 100));

    // 空的 game_item 容器（玩家手牌也走这里，简化）
    let empty_items: Arc<Vec<Arc<dyn GameItem>>> = Arc::new(Vec::new());

    // 两个玩家，各质押 10
    let player = Arc::new(Player::new(
        GameProject::TexasHoldemPoker,
        PlayerRole::Player,
        alice.clone(),
        empty_items.clone(),
        Arc::new(Mutex::new(10)),
    ));
    let dealer = Arc::new(Player::new(
        GameProject::TexasHoldemPoker,
        PlayerRole::Dealer,
        bob.clone(),
        empty_items.clone(),
        Arc::new(Mutex::new(10)),
    ));

    let game_items: Arc<Mutex<Vec<Arc<dyn GameItem>>>> = Arc::new(Mutex::new(Vec::new()));
    let rule = build_compare_high_rule();
    let mut game = Game::new(game_items.clone(), rule);

    game.player_join(vec![player.clone(), dealer.clone()]);
    game.game_start();
    game.game_progress();
    game.game_finish();

    // 打印结果
    let items = game_items.lock().unwrap();
    let c0 = items[0].as_any().downcast_ref::<Card>().unwrap();
    let c1 = items[1].as_any().downcast_ref::<Card>().unwrap();
    println!("玩家牌:  {:?}", c0);
    println!("庄家牌:  {:?}", c1);
    println!("玩家筹码: {}", *player.token.lock().unwrap());
    println!("庄家筹码: {}", *dealer.token.lock().unwrap());
}
```

---

## 1.4 单元测试

新建文件：`backend/tests/compare_high.rs`

```rust
use std::sync::{Arc, Mutex};
use web3gambledapp_backend::*;   // 按实际 crate name 调整

#[test]
fn winner_takes_stake() {
    // 用确定性的牌序（不调用 seed_shuffle，直接注入两张已知牌）
    // 验证：玩家 Ace vs 庄家 Five → 玩家 token 从 10 变 20，庄家变 0
    // ...构造 game，手动 push 两张 Card 进 game_items，跑 game_progress + game_finish
    assert_eq!(...);
}
```

> 要让规则可测试，需要把"发牌"与"比较"解耦：把 `game_start` 的发牌逻辑抽成 `deal(deck) -> [Card; 2]`，测试时直接构造牌序。这是 Phase 1 的可选重构，但建议做——Phase 2 德州扑克会复用这个测试模式。

---

## 1.5 已知坑 & 决策记录

| 问题 | 决策 |
|---|---|
| `&'static mut GameRule` 无法在 main 构造 | 改 `Arc<GameRule>` |
| `Player.user: &'static User` | 改 `Arc<User>` |
| `Player.token: u16` 不可变 | 改 `Arc<Mutex<u16>>` |
| `GameItem` 需要 downcast 取具体 `Card` | 依赖 `GameItem: Any`，必要时加 `as_any()` |
| 洗牌不能引入 `rand`（Phase 0 想零依赖） | 用 SystemTime + LCG；Phase 2 起引入 `rand` |
| `GameState` 当前定义在 `game.rs` 私有 | 若 `compare_high.rs` 编译报私有，把 `GameState` 改 `pub` 或移到独立模块 |

---

## 验收清单

- [ ] `cargo build` 零错误
- [ ] `cargo run` 输出形如：
      ```
      玩家牌:  Card { suit: Spades, rank: Ace }
      庄家牌:  Card { suit: Diamonds, rank: Five }
      玩家筹码: 20
      庄家筹码: 0
      ```
- [ ] `cargo test` 至少 1 个测试断言胜负结算正确
- [ ] 跑 3 次，结果会因洗牌变化（证明不是写死）

跑通后进入 [Phase 2](phase-2-texas-holdem.md)。
