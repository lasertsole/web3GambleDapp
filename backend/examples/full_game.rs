use std::sync::{Arc, Mutex};

use gambling::game::game::Game;
use gambling::game::game_item::GameItem;
use gambling::game::game_projects::game_project::GameProject;
use gambling::game::game_projects::texas_holdem_poker::build_texas_holdem_rule;
use gambling::game::game_items::poker::{evaluate_7, Card};
use gambling::game::player::{Player, PlayerRole};
use gambling::user::user::User;

fn main() {
    let game_items: Arc<Mutex<Vec<Arc<dyn GameItem>>>> = Arc::new(Mutex::new(Vec::new()));
    let players: Vec<Arc<Player>> = (1..=4)
        .map(|id| {
            Arc::new(Player::new(
                GameProject::TexasHoldemPoker,
                PlayerRole::Player,
                Arc::new(User::new(id, format!("Player {id}"), 100)),
                game_items.clone(),
                10,
            ))
        })
        .collect();

    let mut game = Game::new(game_items, build_texas_holdem_rule());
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

    let ctx = game.game_context();
    let ctx = ctx.lock().unwrap();
    let community = ctx
        .get("community")
        .unwrap()
        .downcast_ref::<Arc<Mutex<Vec<Card>>>>()
        .unwrap();
    let hands = ctx
        .get("hands")
        .unwrap()
        .downcast_ref::<Arc<Mutex<std::collections::HashMap<usize, Vec<Card>>>>>()
        .unwrap();

    println!("公共牌: {:?}", community.lock().unwrap());
    for player in &players {
        let hole = hands
            .lock()
            .unwrap()
            .get(&(Arc::as_ptr(player) as usize))
            .cloned()
            .unwrap_or_default();
        let mut seven = hole.clone();
        seven.extend(community.lock().unwrap().iter().copied());
        let best = if seven.len() == 7 {
            format!("{:?}", evaluate_7(&seven))
        } else {
            "incomplete".to_string()
        };
        println!(
            "{} 底牌: {:?} | 最佳牌型: {} | 筹码: {}",
            player.user().name(),
            hole,
            best,
            player.token()
        );
    }
}
