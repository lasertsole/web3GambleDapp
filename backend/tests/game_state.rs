//! Phase 6 测试补强：状态机守卫（任务 2）与单房人数上限排查（任务 3）。
//!
//! `Game::translate_game_state` 内部用 `assert_eq!` 守卫状态迁移，这里用
//! `#[should_panic]` 固化「非法迁移必须 panic」的契约，并验证合法路径不 panic。

use std::sync::{Arc, Mutex};

use gambling::api::state::{join_room, AppState};
use gambling::game::game::Game;
use gambling::game::game::GameState;
use gambling::game::game_item::GameItem;
use gambling::game::game_projects::compare_high::build_compare_high_rule;
use gambling::game::game_projects::game_project::GameProject;
use gambling::game::player::{Player, PlayerRole};
use gambling::user::user::User;

fn new_game_with_two_players() -> Game {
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

    let mut game = Game::new(game_items, build_compare_high_rule());
    game.player_join(players);
    game
}

fn state_of(game: &Game) -> GameState {
    *game.game_state().lock().unwrap()
}

/// 未开局（NotStarted）调用 `game_pause()` 属于非法迁移，必须 panic。
#[test]
#[should_panic(expected = "game state isn't InProgress")]
fn pause_before_start_panics() {
    let mut game = new_game_with_two_players();
    assert_eq!(state_of(&game), GameState::NotStarted);
    game.game_pause();
}

/// 已结束（Finished）调用 `game_progress()` 属于非法迁移，必须 panic。
#[test]
#[should_panic(expected = "game state isn't InProgress")]
fn progress_after_finish_panics() {
    let mut game = new_game_with_two_players();
    game.game_start();
    game.game_finish();
    assert_eq!(state_of(&game), GameState::Finished);
    game.game_progress();
}

/// 合法路径 NotStarted -> InProgress -> Paused -> InProgress -> Finished
/// 不应 panic，且 `game_state()` 读到正确状态。
#[test]
fn legal_state_transitions_do_not_panic() {
    let mut game = new_game_with_two_players();
    assert_eq!(state_of(&game), GameState::NotStarted);

    game.game_start();
    assert_eq!(state_of(&game), GameState::InProgress);

    game.game_pause();
    assert_eq!(state_of(&game), GameState::Paused);

    game.game_resume();
    assert_eq!(state_of(&game), GameState::InProgress);

    game.game_finish();
    assert_eq!(state_of(&game), GameState::Finished);
}

/// 任务 3 发现：`AppState::join_room` 目前只做重复玩家校验，没有任何人数上限，
/// 因此第 11 名玩家仍可加入。Phase 6 的「单房 ≤ 10 人」目标尚未落到引擎。
/// 按计划要求不新增业务限制；本测试仅把当前行为固化为证据。
/// 将来若实现上限，请把第 11 次 join 的断言改为 `is_err()`。
#[test]
fn room_has_no_player_cap_yet() {
    let state = Arc::new(AppState::new());
    let room = state.create_room("compare_high", 10).unwrap();

    for id in 1..=10 {
        join_room(&room, id, &format!("P{id}")).expect("前 10 名玩家应当能加入");
    }
    assert_eq!(room.players.lock().unwrap().len(), 10);

    let eleventh = join_room(&room, 11, "P11");
    assert!(
        eleventh.is_ok(),
        "引擎当前缺少单房人数上限（发现已记录到 TODO/sherry-runtime-report.md）"
    );
    assert_eq!(room.players.lock().unwrap().len(), 11);
}
