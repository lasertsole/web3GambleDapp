use std::sync::{Arc, Mutex};

use gambling::game::game::Game;
use gambling::game::game_item::GameItem;
use gambling::game::game_projects::compare_high::build_compare_high_rule_with_deck;
use gambling::game::game_projects::game_project::GameProject;
use gambling::game::game_items::poker::poker::{Card, Rank, Suit};
use gambling::game::player::{Player, PlayerRole};
use gambling::user::user::User;

fn run_round(player_rank: Rank, dealer_rank: Rank) -> (u16, u16) {
    let deck = vec![
        Card::new(Suit::Spades, player_rank),
        Card::new(Suit::Hearts, dealer_rank),
    ];
    let game_items: Arc<Mutex<Vec<Arc<dyn GameItem>>>> = Arc::new(Mutex::new(Vec::new()));
    let player = Arc::new(Player::new(
        GameProject::TexasHoldemPoker,
        PlayerRole::Player,
        Arc::new(User::new(1, "Alice".into(), 100)),
        game_items.clone(),
        10,
    ));
    let dealer = Arc::new(Player::new(
        GameProject::TexasHoldemPoker,
        PlayerRole::Dealer,
        Arc::new(User::new(2, "Bob".into(), 100)),
        game_items.clone(),
        10,
    ));

    let mut game = Game::new(game_items, build_compare_high_rule_with_deck(deck));
    game.player_join(vec![player.clone(), dealer.clone()]);
    game.game_start();
    game.game_progress();
    game.game_finish();

    (player.token(), dealer.token())
}

#[test]
fn player_wins_with_higher_rank() {
    assert_eq!(run_round(Rank::Ace, Rank::Five), (20, 0));
}

#[test]
fn dealer_wins_when_player_has_lower_rank() {
    assert_eq!(run_round(Rank::Two, Rank::King), (0, 20));
}
