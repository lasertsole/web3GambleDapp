use std::any::Any;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::game::game_item::GameItem;
use crate::game::game_rule::{CompareCB, GameCB, GameRule, PlayersCB};
use crate::game::game_items::poker::poker::{get_all_cards, Card, Rank};
use crate::game::player::Player;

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

/// 默认规则：用系统时间洗牌。
pub fn build_compare_high_rule() -> Arc<GameRule> {
    let mut deck = get_all_cards();
    seed_shuffle(&mut deck);
    build_compare_high_rule_with_deck(deck)
}

/// 可注入确定牌序，便于单元测试。
pub fn build_compare_high_rule_with_deck(deck: Vec<Card>) -> Arc<GameRule> {
    assert!(deck.len() >= 2, "compare_high needs at least two cards");
    let deck = Arc::new(Mutex::new(deck));

    let compare: CompareCB = Arc::new(|a, b, _ctx| match (a.first(), b.first()) {
        (Some(left), Some(right)) => match (
            left.as_any().downcast_ref::<Card>(),
            right.as_any().downcast_ref::<Card>(),
        ) {
            (Some(left), Some(right)) => rank_value(left.rank) >= rank_value(right.rank),
            _ => false,
        },
        _ => false,
    });

    let allocate: GameCB = Arc::new(|_players, _items, _ctx| {});

    let game_start: GameCB = Arc::new(move |_players, game_items, ctx| {
        let (first, second, remaining) = {
            let mut deck = deck.lock().unwrap();
            let first = deck.remove(0);
            let second = deck.remove(0);
            (first, second, deck.clone())
        };

        let mut items = game_items.lock().unwrap();
        items.push(Arc::new(first) as Arc<dyn GameItem>);
        items.push(Arc::new(second) as Arc<dyn GameItem>);
        drop(items);

        ctx.lock().unwrap().insert(
            "deck".to_string(),
            Arc::new(Mutex::new(remaining)) as Arc<dyn Any + Send + Sync>,
        );
    });

    let game_progress: GameCB = Arc::new(|players, game_items, ctx| {
        let items = game_items.lock().unwrap();
        let player_card = items[0]
            .as_any()
            .downcast_ref::<Card>()
            .expect("first game item must be a Card");
        let dealer_card = items[1]
            .as_any()
            .downcast_ref::<Card>()
            .expect("second game item must be a Card");
        let player_rank = rank_value(player_card.rank);
        let dealer_rank = rank_value(dealer_card.rank);
        drop(items);

        let players = players.lock().unwrap();
        let winner_index = if player_rank >= dealer_rank { 0 } else { 1 };
        let winner = players
            .get(winner_index)
            .cloned()
            .expect("compare_high needs two players");
        drop(players);

        ctx.lock().unwrap().insert(
            "winner".to_string(),
            Arc::new(winner) as Arc<dyn Any + Send + Sync>,
        );
    });

    let game_pause: GameCB = Arc::new(|_, _, _| {});
    let game_resume: GameCB = Arc::new(|_, _, _| {});

    let game_finish: GameCB = Arc::new(|players, _game_items, ctx| {
        let winner = {
            let ctx = ctx.lock().unwrap();
            match ctx.get("winner") {
                Some(value) => {
                    let winner = value
                        .clone()
                        .downcast::<Arc<Player>>()
                        .expect("winner must be Arc<Player>");
                    (*winner).clone()
                }
                None => return,
            }
        };

        for player in players.lock().unwrap().iter() {
            if Arc::ptr_eq(player, &winner) {
                player.set_token(player.token().saturating_add(10));
            } else {
                player.set_token(player.token().saturating_sub(10));
            }
        }
    });

    let game_wait_start: GameCB = Arc::new(|_, _, _| {});
    let game_timeout: GameCB = Arc::new(|_, _, _| {});

    let players_join: PlayersCB = Arc::new(|_, _, _, _, _| {});
    let players_leave: PlayersCB = Arc::new(|_, _, _, _, _| {});
    let players_timeout: PlayersCB = Arc::new(|_, _, _, _, _| {});

    Arc::new(
        GameRule::new(
            compare,
            allocate,
            game_start,
            game_progress,
            game_pause,
            game_resume,
            game_finish,
            game_wait_start,
            game_timeout,
            None,
            None,
            players_join,
            players_leave,
            players_timeout,
            None,
            None,
        )
        .expect("compare_high rule config is valid"),
    )
}

/// 简易洗牌：系统时间 + LCG。Phase 2 起替换为 rand。
fn seed_shuffle(deck: &mut Vec<Card>) {
    let mut seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    for i in (1..deck.len()).rev() {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let j = (seed >> 33) as usize % (i + 1);
        deck.swap(i, j);
    }
}

#[allow(dead_code)]
fn _assert_send_sync<T: Send + Sync>() {}
