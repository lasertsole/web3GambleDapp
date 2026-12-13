use std::sync::{Arc, Mutex};

use gambling::game::game::Game;
use gambling::game::game_item::GameItem;
use gambling::game::game_items::poker::hand_rank::{evaluate_5, evaluate_7, HandRankCategory};
use gambling::game::game_items::poker::poker::{Card, Rank, Suit};
use gambling::game::game_projects::game_project::GameProject;
use gambling::game::game_projects::texas_holdem_poker::build_texas_holdem_rule_with_seed;
use gambling::game::player::{Player, PlayerRole};
use gambling::user::user::User;

fn card(suit: Suit, rank: Rank) -> Card {
    Card::new(suit, rank)
}

#[test]
fn straight_beats_pair() {
    let straight = vec![
        card(Suit::Spades, Rank::Two),
        card(Suit::Hearts, Rank::Three),
        card(Suit::Clubs, Rank::Four),
        card(Suit::Diamonds, Rank::Five),
        card(Suit::Spades, Rank::Six),
    ];
    let pair = vec![
        card(Suit::Spades, Rank::Ace),
        card(Suit::Hearts, Rank::Ace),
        card(Suit::Clubs, Rank::King),
        card(Suit::Diamonds, Rank::Queen),
        card(Suit::Spades, Rank::Jack),
    ];
    assert!(evaluate_5(&straight) > evaluate_5(&pair));
}

#[test]
fn royal_flush_is_top() {
    let royal = vec![
        card(Suit::Hearts, Rank::Ace),
        card(Suit::Hearts, Rank::King),
        card(Suit::Hearts, Rank::Queen),
        card(Suit::Hearts, Rank::Jack),
        card(Suit::Hearts, Rank::Ten),
    ];
    let straight_flush = vec![
        card(Suit::Spades, Rank::Nine),
        card(Suit::Spades, Rank::Ten),
        card(Suit::Spades, Rank::Jack),
        card(Suit::Spades, Rank::Queen),
        card(Suit::Spades, Rank::King),
    ];
    assert_eq!(evaluate_5(&royal).category, HandRankCategory::RoyalFlush);
    assert!(evaluate_5(&royal) > evaluate_5(&straight_flush));
}

#[test]
fn full_house_beats_flush() {
    let full_house = vec![
        card(Suit::Spades, Rank::Nine),
        card(Suit::Hearts, Rank::Nine),
        card(Suit::Clubs, Rank::Nine),
        card(Suit::Diamonds, Rank::King),
        card(Suit::Spades, Rank::King),
    ];
    let flush = vec![
        card(Suit::Hearts, Rank::Ace),
        card(Suit::Hearts, Rank::Queen),
        card(Suit::Hearts, Rank::Jack),
        card(Suit::Hearts, Rank::Seven),
        card(Suit::Hearts, Rank::Three),
    ];
    assert!(evaluate_5(&full_house) > evaluate_5(&flush));
}

#[test]
fn best_of_7_finds_straight_flush() {
    let cards = vec![
        card(Suit::Clubs, Rank::Ace),
        card(Suit::Diamonds, Rank::King),
        card(Suit::Spades, Rank::Two),
        card(Suit::Spades, Rank::Three),
        card(Suit::Spades, Rank::Four),
        card(Suit::Spades, Rank::Five),
        card(Suit::Spades, Rank::Six),
    ];
    assert_eq!(evaluate_7(&cards).category, HandRankCategory::StraightFlush);
}

#[test]
fn full_game_sweeps_pot_to_best_hand() {
    let game_items: Arc<Mutex<Vec<Arc<dyn GameItem>>>> = Arc::new(Mutex::new(Vec::new()));
    let players: Vec<Arc<Player>> = (1..=4)
        .map(|id| {
            Arc::new(Player::new(
                GameProject::TexasHoldemPoker,
                PlayerRole::Player,
                Arc::new(User::new(id, format!("P{id}"), 100)),
                game_items.clone(),
                10,
            ))
        })
        .collect();

    let mut game = Game::new(game_items, build_texas_holdem_rule_with_seed(42));
    game.player_join(players.clone());
    game.game_start();
    for _ in 0..4 {
        game.game_progress();
    }

    {
        let ctx = game.game_context();
        let ctx = ctx.lock().unwrap();
        let pot = ctx
            .get("pot")
            .unwrap()
            .downcast_ref::<Arc<Mutex<u32>>>()
            .unwrap();
        *pot.lock().unwrap() = 40;
    }
    game.game_finish();

    let total: u16 = players.iter().map(|player| player.token() - 10).sum();
    assert_eq!(total, 40);
}

/// 平局 split pot：公共牌本身构成红桃皇家同花顺，双方底牌不影响最佳牌型，
/// `evaluate_7` 对两人返回同一个 `HandEvaluation`，奖池 40 应对半平分（各 +20），
/// 且两人筹码增量之和 == 奖池总额，奖池被清空。
#[test]
fn split_pot_on_tie() {
    use gambling::game::game_items::poker::poker::Card;
    use std::collections::HashMap;

    let game_items: Arc<Mutex<Vec<Arc<dyn GameItem>>>> = Arc::new(Mutex::new(Vec::new()));
    let players: Vec<Arc<Player>> = (1..=2)
        .map(|id| {
            Arc::new(Player::new(
                GameProject::TexasHoldemPoker,
                PlayerRole::Player,
                Arc::new(User::new(id, format!("P{id}"), 100)),
                game_items.clone(),
                10,
            ))
        })
        .collect();

    let mut game = Game::new(game_items, build_texas_holdem_rule_with_seed(2024));
    game.player_join(players.clone());
    game.game_start();

    let ctx = game.game_context();
    let ctx = ctx.lock().unwrap();
    let hands = ctx
        .get("hands")
        .unwrap()
        .downcast_ref::<Arc<Mutex<HashMap<usize, Vec<Card>>>>>()
        .unwrap()
        .clone();
    let community = ctx
        .get("community")
        .unwrap()
        .downcast_ref::<Arc<Mutex<Vec<Card>>>>()
        .unwrap()
        .clone();
    let pot = ctx
        .get("pot")
        .unwrap()
        .downcast_ref::<Arc<Mutex<u32>>>()
        .unwrap()
        .clone();
    drop(ctx);

    // 公共牌：红桃 A K Q J T —— 双方都只能做出红桃皇家同花顺。
    let royal = vec![
        card(Suit::Hearts, Rank::Ace),
        card(Suit::Hearts, Rank::King),
        card(Suit::Hearts, Rank::Queen),
        card(Suit::Hearts, Rank::Jack),
        card(Suit::Hearts, Rank::Ten),
    ];
    {
        let mut hands = hands.lock().unwrap();
        hands.insert(
            Arc::as_ptr(&players[0]) as usize,
            vec![
                card(Suit::Clubs, Rank::Two),
                card(Suit::Diamonds, Rank::Three),
            ],
        );
        hands.insert(
            Arc::as_ptr(&players[1]) as usize,
            vec![
                card(Suit::Clubs, Rank::Four),
                card(Suit::Diamonds, Rank::Five),
            ],
        );
    }
    *community.lock().unwrap() = royal;

    // 底牌 + 公共牌对双方等价，确认评估结果确实相同。
    let seven: Vec<Card> = {
        let hands = hands.lock().unwrap();
        let mut seven = hands[&(Arc::as_ptr(&players[0]) as usize)].clone();
        seven.extend(community.lock().unwrap().iter().copied());
        seven
    };
    assert_eq!(seven.len(), 7);
    let tied = evaluate_7(&seven);

    *pot.lock().unwrap() = 40;

    let before: Vec<u16> = players.iter().map(|player| player.token()).collect();
    game.game_finish();

    let deltas: Vec<i32> = players
        .iter()
        .zip(before.iter())
        .map(|(player, start)| player.token() as i32 - *start as i32)
        .collect();

    assert_eq!(
        evaluate_7(&{
            let hands = hands.lock().unwrap();
            let mut other = hands[&(Arc::as_ptr(&players[1]) as usize)].clone();
            other.extend(community.lock().unwrap().iter().copied());
            other
        }),
        tied,
        "双方 7 张牌的最佳牌型必须完全相同"
    );
    assert_eq!(deltas[0], deltas[1], "平局时两人筹码增量必须相等");
    assert_eq!(deltas[0], 20, "40 的奖池两人平分，每人 +20");
    assert_eq!(
        deltas.iter().sum::<i32>(),
        40,
        "筹码增量之和必须等于奖池总额"
    );
    assert_eq!(*pot.lock().unwrap(), 0, "分发后奖池必须清空");
}

/// 回归测试：共享状态必须以 Arc<Mutex<T>> 作为 dyn Any 的具体类型。
/// 曾经这里的写入是 Arc::new(Mutex::new(x)) as Arc<dyn Any>，导致读取侧
/// downcast_ref::<Arc<Mutex<T>>>() 全部返回 None，整局在 game_progress 处 panic。
#[test]
fn context_shared_state_downcasts_to_arc_mutex() {
    use gambling::game::game_items::poker::poker::Card;
    use gambling::game::game_projects::texas_holdem_poker::BettingRound;

    let game_items: Arc<Mutex<Vec<Arc<dyn GameItem>>>> = Arc::new(Mutex::new(Vec::new()));
    let players: Vec<Arc<Player>> = (1..=2)
        .map(|id| {
            Arc::new(Player::new(
                GameProject::TexasHoldemPoker,
                PlayerRole::Player,
                Arc::new(User::new(id, format!("P{id}"), 100)),
                game_items.clone(),
                10,
            ))
        })
        .collect();

    let mut game = Game::new(game_items, build_texas_holdem_rule_with_seed(7));
    game.player_join(players);
    game.game_start();

    let ctx = game.game_context();
    let ctx = ctx.lock().unwrap();

    let round = ctx
        .get("round")
        .and_then(|v| v.downcast_ref::<Arc<Mutex<BettingRound>>>())
        .expect("round must downcast to Arc<Mutex<BettingRound>>");
    assert_eq!(*round.lock().unwrap(), BettingRound::PreFlop);

    let pot = ctx
        .get("pot")
        .and_then(|v| v.downcast_ref::<Arc<Mutex<u32>>>())
        .expect("pot must downcast to Arc<Mutex<u32>>");
    assert_eq!(*pot.lock().unwrap(), 0);

    let hands = ctx
        .get("hands")
        .and_then(|v| v.downcast_ref::<Arc<Mutex<std::collections::HashMap<usize, Vec<Card>>>>>())
        .expect("hands must downcast to Arc<Mutex<HashMap<usize, Vec<Card>>>>>");
    assert_eq!(hands.lock().unwrap().len(), 2);

    let community = ctx
        .get("community")
        .and_then(|v| v.downcast_ref::<Arc<Mutex<Vec<Card>>>>())
        .expect("community must downcast to Arc<Mutex<Vec<Card>>>>");
    assert!(community.lock().unwrap().is_empty());
}

/// 公共牌按轮次发齐：flop 3 张、turn 1 张、river 1 张，共 5 张。
#[test]
fn community_cards_deal_five_across_rounds() {
    use gambling::game::game_items::poker::poker::Card;

    let game_items: Arc<Mutex<Vec<Arc<dyn GameItem>>>> = Arc::new(Mutex::new(Vec::new()));
    let players: Vec<Arc<Player>> = (1..=3)
        .map(|id| {
            Arc::new(Player::new(
                GameProject::TexasHoldemPoker,
                PlayerRole::Player,
                Arc::new(User::new(id, format!("P{id}"), 100)),
                game_items.clone(),
                10,
            ))
        })
        .collect();

    let mut game = Game::new(game_items, build_texas_holdem_rule_with_seed(99));
    game.player_join(players);
    game.game_start();

    let ctx = game.game_context();
    let community = {
        let ctx = ctx.lock().unwrap();
        ctx.get("community")
            .and_then(|v| v.downcast_ref::<Arc<Mutex<Vec<Card>>>>())
            .unwrap()
            .clone()
    };

    game.game_progress(); // PreFlop -> Flop: +3
    assert_eq!(community.lock().unwrap().len(), 3);
    game.game_progress(); // Flop -> Turn: +1
    assert_eq!(community.lock().unwrap().len(), 4);
    game.game_progress(); // Turn -> River: +1
    assert_eq!(community.lock().unwrap().len(), 5);
    game.game_progress(); // River -> Showdown: no new cards
    assert_eq!(community.lock().unwrap().len(), 5);
}
