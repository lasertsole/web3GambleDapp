use std::env;
use std::sync::{Arc, Mutex};

use gambling::api::server::run_server;
use gambling::game::game::Game;
use gambling::game::game_item::GameItem;
use gambling::game::game_projects::compare_high::build_compare_high_rule;
use gambling::game::game_projects::game_project::GameProject;
use gambling::game::game_items::poker::poker::{get_all_cards, Card};
use gambling::game::player::{Player, PlayerRole};
use gambling::user::user::User;

fn main() {
    if env::args().nth(1).as_deref() == Some("demo") {
        run_demo();
        return;
    }

    let addr = env::var("GAMBLE_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".to_string());
    if let Err(error) = run_server(&addr) {
        eprintln!("server failed: {}", error);
        std::process::exit(1);
    }
}

fn run_demo() {
    println!("deck sample: {:?}", get_all_cards().first());

    let alice = Arc::new(User::new(1, "Alice".into(), 100));
    let bob = Arc::new(User::new(2, "Bob".into(), 100));

    let game_items: Arc<Mutex<Vec<Arc<dyn GameItem>>>> = Arc::new(Mutex::new(Vec::new()));

    let player = Arc::new(Player::new(
        GameProject::TexasHoldemPoker,
        PlayerRole::Player,
        alice,
        game_items.clone(),
        10,
    ));
    let dealer = Arc::new(Player::new(
        GameProject::TexasHoldemPoker,
        PlayerRole::Dealer,
        bob,
        game_items.clone(),
        10,
    ));

    let mut game = Game::new(game_items.clone(), build_compare_high_rule());
    game.player_join(vec![player.clone(), dealer.clone()]);
    game.game_start();
    game.game_progress();
    game.game_finish();

    let items = game_items.lock().unwrap();
    let player_card = items[0]
        .as_any()
        .downcast_ref::<Card>()
        .expect("first item must be Card");
    let dealer_card = items[1]
        .as_any()
        .downcast_ref::<Card>()
        .expect("second item must be Card");
    println!("玩家牌:  {:?}", player_card);
    println!("庄家牌:  {:?}", dealer_card);
    println!("玩家筹码: {}", player.token());
    println!("庄家筹码: {}", dealer.token());
}
