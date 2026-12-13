use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc::Sender, Arc, Mutex, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::api::event::{json_quote, EventOut};
use crate::game::game::Game;
use crate::game::game_item::GameItem;
use crate::game::game_projects::compare_high::build_compare_high_rule;
use crate::game::game_projects::texas_holdem_poker::build_texas_holdem_rule;
use crate::game::player::{Player, PlayerRole};
use crate::user::user::User;

pub struct Room {
    pub id: String,
    pub game_kind: String,
    pub buy_in: u32,
    pub game_items: Arc<Mutex<Vec<Arc<dyn GameItem>>>>,
    pub game: Mutex<Game>,
    pub players: Mutex<Vec<Arc<Player>>>,
    pub subscribers: Mutex<Vec<Sender<String>>>,
    pub events: Mutex<Vec<EventOut>>,
}

pub struct AppState {
    pub rooms: RwLock<HashMap<String, Arc<Room>>>,
    next_id: AtomicU64,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            rooms: RwLock::new(HashMap::new()),
            next_id: AtomicU64::new(1),
        }
    }

    pub fn create_room(&self, game_kind: &str, buy_in: u32) -> Result<Arc<Room>, String> {
        let rule = match game_kind {
            "compare_high" => build_compare_high_rule(),
            "texas_holdem" => build_texas_holdem_rule(),
            other => return Err(format!("unknown game: {}", other)),
        };
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let id = format!("r-{}-{:x}", stamp, self.next_id.fetch_add(1, Ordering::Relaxed));
        let game_items = Arc::new(Mutex::new(Vec::new()));
        let room = Arc::new(Room {
            id: id.clone(),
            game_kind: game_kind.to_string(),
            buy_in,
            game_items: game_items.clone(),
            game: Mutex::new(Game::new(game_items, rule)),
            players: Mutex::new(Vec::new()),
            subscribers: Mutex::new(Vec::new()),
            events: Mutex::new(Vec::new()),
        });
        self.rooms.write().unwrap().insert(id, room.clone());
        Ok(room)
    }

    pub fn get_room(&self, id: &str) -> Option<Arc<Room>> {
        self.rooms.read().unwrap().get(id).cloned()
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

pub fn subscribe(room: &Arc<Room>, tx: Sender<String>) {
    room.subscribers.lock().unwrap().push(tx);
    let replay = room.events.lock().unwrap().clone();
    for event in replay {
        let _ = room
            .subscribers
            .lock()
            .unwrap()
            .last()
            .unwrap()
            .send(event.to_json());
    }
}

pub fn broadcast(room: &Arc<Room>, event: EventOut) {
    room.events.lock().unwrap().push(event.clone());
    let json = event.to_json();
    let subscribers = room.subscribers.lock().unwrap().clone();
    let mut alive = Vec::new();
    for tx in subscribers {
        if tx.send(json.clone()).is_ok() {
            alive.push(tx);
        }
    }
    *room.subscribers.lock().unwrap() = alive;
}

pub fn join_room(room: &Arc<Room>, player_id: u32, name: &str) -> Result<(), String> {
    let mut players = room.players.lock().unwrap();
    if players.iter().any(|player| player.user().id() == player_id) {
        return Err("player already joined".to_string());
    }
    let player = Arc::new(Player::new(
        crate::game::game_projects::game_project::GameProject::TexasHoldemPoker,
        PlayerRole::Player,
        Arc::new(User::new(player_id, name.to_string(), 100)),
        room.game_items.clone(),
        room.buy_in.min(u16::MAX as u32) as u16,
    ));
    players.push(player);
    drop(players);

    broadcast(
        room,
        EventOut::PlayerJoined {
            player_id,
            name: name.to_string(),
        },
    );
    Ok(())
}

pub fn start_game(room: &Arc<Room>) -> Result<(), String> {
    let players = room.players.lock().unwrap().clone();
    if players.is_empty() {
        return Err("room has no players".to_string());
    }
    room.game.lock().unwrap().player_join(players);
    room.game.lock().unwrap().game_start();
    broadcast(
        room,
        EventOut::GameStarted {
            room_id: room.id.clone(),
        },
    );

    if room.game_kind == "compare_high" {
        room.game.lock().unwrap().game_progress();
        broadcast_community(room);
        room.game.lock().unwrap().game_finish();
        broadcast_winner(room);
    } else {
        room.game.lock().unwrap().game_progress();
        broadcast_community(room);
    }
    Ok(())
}

pub fn player_action(room: &Arc<Room>, player_id: u32, action: &str, amount: Option<u32>) -> Result<(), String> {
    let player = room
        .players
        .lock()
        .unwrap()
        .iter()
        .find(|candidate| candidate.user().id() == player_id)
        .cloned()
        .ok_or_else(|| "player not in room".to_string())?;

    broadcast(
        room,
        EventOut::PlayerAction {
            player_id,
            action: action.to_string(),
            amount,
        },
    );

    let action_enum = match action {
        "fold" => crate::game::game::Action::Fold,
        "call" => crate::game::game::Action::Call,
        "raise" => crate::game::game::Action::Raise(amount.unwrap_or(0)),
        other => return Err(format!("unknown action: {}", other)),
    };
    room.game.lock().unwrap().player_action(player, action_enum);

    room.game.lock().unwrap().game_progress();
    broadcast_community(room);

    let round = room
        .game
        .lock()
        .unwrap()
        .game_context()
        .lock()
        .unwrap()
        .get("round")
        .and_then(|value| {
            value
                .downcast_ref::<Arc<Mutex<crate::game::game_projects::texas_holdem_poker::BettingRound>>>()
                .cloned()
        });
    if let Some(round) = round {
        if *round.lock().unwrap()
            == crate::game::game_projects::texas_holdem_poker::BettingRound::Showdown
        {
            room.game.lock().unwrap().game_finish();
            broadcast_winner(room);
        }
    }
    Ok(())
}

fn broadcast_community(room: &Arc<Room>) {
    let ctx = room.game.lock().unwrap().game_context();
    let ctx = ctx.lock().unwrap();
    let cards = ctx
        .get("community")
        .and_then(|value| value.downcast_ref::<Arc<Mutex<Vec<crate::game::game_items::poker::Card>>>>());
    if let Some(cards) = cards {
        for card in cards.lock().unwrap().iter() {
            broadcast(
                room,
                EventOut::CommunityCard {
                    card: format!("{:?}{:?}", card.suit, card.rank),
                },
            );
        }
    }
}

fn broadcast_winner(room: &Arc<Room>) {
    let players = room.players.lock().unwrap();
    let winner = players
        .iter()
        .max_by_key(|player| player.token())
        .cloned();
    let pot = room
        .game
        .lock()
        .unwrap()
        .game_context()
        .lock()
        .unwrap()
        .get("pot")
        .and_then(|value| value.downcast_ref::<Arc<Mutex<u32>>>())
        .map(|pot| *pot.lock().unwrap())
        .unwrap_or(0);
    if let Some(winner) = winner {
        broadcast(
            room,
            EventOut::GameFinished {
                winner_id: winner.user().id(),
                hand_desc: "best hand".to_string(),
                pot,
            },
        );
    }
}

pub fn room_snapshot(room: &Arc<Room>) -> String {
    let players = room.players.lock().unwrap();
    let player_json: Vec<String> = players
        .iter()
        .map(|player| {
            format!(
                "{{\"id\":{},\"name\":{},\"token\":{}}}",
                player.user().id(),
                json_quote(player.user().name()),
                player.token()
            )
        })
        .collect();
    format!(
        "{{\"ok\":true,\"room_id\":{},\"game\":{},\"players\":[{}]}}",
        json_quote(&room.id),
        json_quote(&room.game_kind),
        player_json.join(",")
    )
}
