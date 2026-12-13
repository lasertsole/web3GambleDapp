use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::game::game_rule::{CompareCB, GameCB, GameRule, PlayersCB};
use crate::game::game_items::poker::deck::Deck;
use crate::game::game_items::poker::hand_rank::{evaluate_7, rank_value, HandEvaluation};
use crate::game::game_items::poker::poker::Card;
use crate::game::player::Player;

/// 把共享状态装进 game_context 时，必须以 `Arc<Mutex<T>>` 作为 `dyn Any` 的具体类型。
///
/// 若写成 `Arc::new(Mutex::new(value)) as Arc<dyn Any + Send + Sync>`，被 unsize 擦除的是
/// `Mutex<T>`，读取侧的 `downcast_ref::<Arc<Mutex<T>>>()` 会失败并返回 None。
/// 这里外层再包一层 Arc，使擦除后的具体类型正是 `Arc<Mutex<T>>`，读到的锁与写入的是同一个实例。
fn shared<T: Any + Send + Sync>(value: T) -> Arc<dyn Any + Send + Sync> {
    Arc::new(Arc::new(Mutex::new(value)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BettingRound {
    PreFlop,
    Flop,
    Turn,
    River,
    Showdown,
}

pub fn build_texas_holdem_rule() -> Arc<GameRule> {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    build_texas_holdem_rule_with_seed(seed)
}

pub fn build_texas_holdem_rule_with_seed(seed: u64) -> Arc<GameRule> {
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

    let game_start: GameCB = Arc::new(move |players, _items, ctx| {
        let mut deck = Deck::new();
        // 每局都用新种子重新洗牌，否则同一个房间「再来一局」会发到完全相同的牌。
        let round_seed = seed.wrapping_add(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos() as u64)
                .unwrap_or(0),
        );
        deck.shuffle_with_seed(round_seed);

        let mut hands: HashMap<usize, Vec<Card>> = HashMap::new();
        for player in players.lock().unwrap().iter() {
            let hand = vec![
                deck.deal().expect("deck has enough cards"),
                deck.deal().expect("deck has enough cards"),
            ];
            hands.insert(Arc::as_ptr(player) as usize, hand);
        }

        let mut ctx = ctx.lock().unwrap();
        ctx.insert("deck".into(), shared(deck));
        ctx.insert("community".into(), shared(Vec::<Card>::new()));
        ctx.insert("hands".into(), shared(hands));
        ctx.insert("pot".into(), shared(0u32));
        ctx.insert("round".into(), shared(BettingRound::PreFlop));
    });

    let game_progress: GameCB = Arc::new(|_players, _items, ctx| {
        let (round, deck, community) = {
            let ctx = ctx.lock().unwrap();
            (
                ctx.get("round")
                    .unwrap()
                    .downcast_ref::<Arc<Mutex<BettingRound>>>()
                    .unwrap()
                    .clone(),
                ctx.get("deck")
                    .unwrap()
                    .downcast_ref::<Arc<Mutex<Deck>>>()
                    .unwrap()
                    .clone(),
                ctx.get("community")
                    .unwrap()
                    .downcast_ref::<Arc<Mutex<Vec<Card>>>>()
                    .unwrap()
                    .clone(),
            )
        };

        let mut round = round.lock().unwrap();
        let mut deck = deck.lock().unwrap();
        let mut community = community.lock().unwrap();

        match *round {
            BettingRound::PreFlop => {
                for _ in 0..3 {
                    community.push(deck.deal().expect("deck has enough cards"));
                }
                *round = BettingRound::Flop;
            }
            BettingRound::Flop => {
                community.push(deck.deal().expect("deck has enough cards"));
                *round = BettingRound::Turn;
            }
            BettingRound::Turn => {
                community.push(deck.deal().expect("deck has enough cards"));
                *round = BettingRound::River;
            }
            BettingRound::River => {
                *round = BettingRound::Showdown;
            }
            BettingRound::Showdown => {}
        }
    });

    let game_pause: GameCB = Arc::new(|_, _, _| {});
    let game_resume: GameCB = Arc::new(|_, _, _| {});

    let game_finish: GameCB = Arc::new(|players, _items, ctx| {
        let (hands, community, pot) = {
            let ctx = ctx.lock().unwrap();
            (
                ctx.get("hands")
                    .unwrap()
                    .downcast_ref::<Arc<Mutex<HashMap<usize, Vec<Card>>>>>()
                    .unwrap()
                    .clone(),
                ctx.get("community")
                    .unwrap()
                    .downcast_ref::<Arc<Mutex<Vec<Card>>>>()
                    .unwrap()
                    .clone(),
                ctx.get("pot")
                    .unwrap()
                    .downcast_ref::<Arc<Mutex<u32>>>()
                    .unwrap()
                    .clone(),
            )
        };

        let hands = hands.lock().unwrap();
        let community = community.lock().unwrap();
        let mut evaluations: Vec<(Arc<Player>, HandEvaluation)> = Vec::new();

        for player in players.lock().unwrap().iter() {
            if let Some(hole_cards) = hands.get(&(Arc::as_ptr(player) as usize)) {
                let mut seven = hole_cards.clone();
                seven.extend(community.iter().copied());
                if seven.len() == 7 {
                    evaluations.push((player.clone(), evaluate_7(&seven)));
                }
            }
        }

        if evaluations.is_empty() {
            return;
        }

        let best = evaluations
            .iter()
            .map(|(_, evaluation)| evaluation.clone())
            .max()
            .unwrap();
        let winners: Vec<Arc<Player>> = evaluations
            .into_iter()
            .filter(|(_, evaluation)| *evaluation == best)
            .map(|(player, _)| player)
            .collect();

        let pot_value = *pot.lock().unwrap();
        if pot_value == 0 {
            return;
        }
        let share = pot_value / winners.len() as u32;
        let share = u16::try_from(share).unwrap_or(u16::MAX);
        for winner in winners {
            winner.set_token(winner.token().saturating_add(share));
        }
        *pot.lock().unwrap() = 0;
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
        .expect("texas_holdem rule config is valid"),
    )
}
