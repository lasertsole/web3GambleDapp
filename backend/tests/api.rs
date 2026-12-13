use std::sync::Arc;

use gambling::api::state::{join_room, start_game, AppState};

#[test]
fn full_flow_two_players() {
    let state = Arc::new(AppState::new());
    let room = state.create_room("compare_high", 10).unwrap();

    join_room(&room, 1, "Alice").unwrap();
    join_room(&room, 2, "Bob").unwrap();
    assert!(
        join_room(&room, 1, "Alice").is_err(),
        "duplicate join must fail"
    );

    start_game(&room).unwrap();

    let players = room.players.lock().unwrap();
    assert_eq!(players.len(), 2);
    let total: u16 = players.iter().map(|player| player.token()).sum();
    assert_eq!(total, 20, "stakes must be conserved");

    let events = room.events.lock().unwrap();
    assert!(events
        .iter()
        .any(|event| format!("{:?}", event).contains("GameStarted")));
    assert!(events
        .iter()
        .any(|event| format!("{:?}", event).contains("GameFinished")));
}

#[test]
fn unknown_game_is_rejected() {
    let state = AppState::new();
    assert!(state.create_room("not_a_game", 10).is_err());
}
