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

/// 每局的手牌表：key 是玩家 Arc 的指针地址，与 texas_holdem 规则里的存放方式一致。
type HandsMap = HashMap<usize, Vec<crate::game::game_items::poker::poker::Card>>;

pub struct Room {
    pub id: String,
    pub game_kind: String,
    pub buy_in: u32,
    pub game_items: Arc<Mutex<Vec<Arc<dyn GameItem>>>>,
    pub game: Mutex<Game>,
    pub players: Mutex<Vec<Arc<Player>>>,
    pub subscribers: Mutex<Vec<Sender<String>>>,
    pub events: Mutex<Vec<EventOut>>,
    /// 当前轮到行动的玩家；None 表示没有进行中的回合。
    pub turn: Mutex<Option<u32>>,
    /// 本局已弃牌的玩家，回合轮转与摊牌结算都要跳过他们。
    pub folded: Mutex<Vec<u32>>,
    /// 已经广播过的公共牌数量，避免每次进度推进都把整副公共牌重发一遍。
    pub community_sent: Mutex<usize>,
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
            turn: Mutex::new(None),
            folded: Mutex::new(Vec::new()),
            community_sent: Mutex::new(0),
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
    *room.folded.lock().unwrap() = Vec::new();
    *room.community_sent.lock().unwrap() = 0;
    *room.turn.lock().unwrap() = None;
    room.game.lock().unwrap().reset_for_new_round();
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
        // 发完翻牌后必须明确轮到谁行动，否则前端永远拿不到 ActionRequired，
        // 行动按钮会一直是禁用状态，牌桌实际上没法打。
        begin_turn(room, None);
    }
    Ok(())
}

/// 当前还可以行动的玩家（未弃牌）。
fn eligible_player_ids(room: &Arc<Room>) -> Vec<u32> {
    let folded = room.folded.lock().unwrap().clone();
    room.players
        .lock()
        .unwrap()
        .iter()
        .map(|player| player.user().id())
        .filter(|id| !folded.contains(id))
        .collect()
}

/// 把行动权交给 after 之后的下一位未弃牌玩家，并广播 ActionRequired。
fn begin_turn(room: &Arc<Room>, after: Option<u32>) {
    let eligible = eligible_player_ids(room);
    if eligible.is_empty() {
        *room.turn.lock().unwrap() = None;
        return;
    }
    let next = match after {
        Some(previous) => eligible
            .iter()
            .position(|id| *id == previous)
            .map(|index| eligible[(index + 1) % eligible.len()])
            .unwrap_or(eligible[0]),
        None => eligible[0],
    };
    *room.turn.lock().unwrap() = Some(next);
    broadcast(
        room,
        EventOut::ActionRequired {
            player_id: next,
            timeout_secs: 30,
        },
    );
}

fn read_pot(room: &Arc<Room>) -> u32 {
    let game = room.game.lock().unwrap();
    let context = game.game_context();
    let context = context.lock().unwrap();
    context
        .get("pot")
        .and_then(|value| value.downcast_ref::<Arc<Mutex<u32>>>())
        .map(|pot| *pot.lock().unwrap())
        .unwrap_or(0)
}

fn add_to_pot(room: &Arc<Room>, delta: u32) -> u32 {
    let game = room.game.lock().unwrap();
    let context = game.game_context();
    let context = context.lock().unwrap();
    if let Some(pot) = context
        .get("pot")
        .and_then(|value| value.downcast_ref::<Arc<Mutex<u32>>>())
    {
        let mut pot = pot.lock().unwrap();
        *pot = pot.saturating_add(delta);
        return *pot;
    }
    0
}

/// 摊牌结算：先记录各玩家筹码，再调用规则里的 game_finish 派发底池，
/// 通过筹码变化反推赢家，最后广播 GameFinished。
fn finish_round(room: &Arc<Room>, pot: u32) {
    let before: Vec<(u32, u16)> = room
        .players
        .lock()
        .unwrap()
        .iter()
        .map(|player| (player.user().id(), player.token()))
        .collect();
    room.game.lock().unwrap().game_finish();
    let after: Vec<(u32, u16)> = room
        .players
        .lock()
        .unwrap()
        .iter()
        .map(|player| (player.user().id(), player.token()))
        .collect();
    let winners: Vec<u32> = after
        .iter()
        .filter(|(id, token)| {
            before
                .iter()
                .find(|(before_id, _)| before_id == id)
                .map(|(_, before_token)| token > before_token)
                .unwrap_or(false)
        })
        .map(|(id, _)| *id)
        .collect();
    let winner_id = winners.first().copied().unwrap_or_else(|| {
        after
            .iter()
            .max_by_key(|(_, token)| *token)
            .map(|(id, _)| *id)
            .unwrap_or(0)
    });
    *room.turn.lock().unwrap() = None;
    broadcast(
        room,
        EventOut::GameFinished {
            winner_id,
            hand_desc: "最佳牌型".to_string(),
            pot,
        },
    );
}

pub fn player_action(room: &Arc<Room>, player_id: u32, action: &str, amount: Option<u32>) -> Result<(), String> {
    // 先校验动作，避免把非法动作也广播出去。
    let action_enum = match action {
        "fold" => crate::game::game::Action::Fold,
        "call" => crate::game::game::Action::Call,
        "raise" => crate::game::game::Action::Raise(amount.unwrap_or(0)),
        other => return Err(format!("unknown action: {}", other)),
    };
    if let Some(expected) = *room.turn.lock().unwrap() {
        if expected != player_id {
            return Err(format!("not your turn, waiting for player {}", expected));
        }
    }

    let player = room
        .players
        .lock()
        .unwrap()
        .iter()
        .find(|candidate| candidate.user().id() == player_id)
        .cloned()
        .ok_or_else(|| "player not in room".to_string())?;

    if matches!(action_enum, crate::game::game::Action::Fold) {
        let mut folded = room.folded.lock().unwrap();
        if !folded.contains(&player_id) {
            folded.push(player_id);
        }
    }

    // 原型阶段筹码不扣减，但底池按动作累积，界面上的底池数字才有意义。
    let pot_delta = match action_enum {
        crate::game::game::Action::Fold => 0,
        crate::game::game::Action::Call => (room.buy_in / 2).max(1),
        crate::game::game::Action::Raise(value) => value,
    };
    let pot = add_to_pot(room, pot_delta);

    broadcast(
        room,
        EventOut::PlayerAction {
            player_id,
            action: action.to_string(),
            amount,
            pot,
        },
    );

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
    let showdown = round
        .map(|round| {
            *round.lock().unwrap()
                == crate::game::game_projects::texas_holdem_poker::BettingRound::Showdown
        })
        .unwrap_or(false);

    if showdown {
        finish_round(room, pot);
    } else {
        begin_turn(room, Some(player_id));
    }
    Ok(())
}

fn broadcast_community(room: &Arc<Room>) {
    let cards = {
        let ctx = room.game.lock().unwrap().game_context();
        let ctx = ctx.lock().unwrap();
        ctx.get("community")
            .and_then(|value| {
                value.downcast_ref::<Arc<Mutex<Vec<crate::game::game_items::poker::poker::Card>>>>()
            })
            .map(|cards| cards.lock().unwrap().clone())
            .unwrap_or_default()
    };

    // 只补发新增的公共牌。之前每次推进都把所有公共牌重发一遍，
    // 前端按事件追加就会看到 3 张变 6 张、重复的牌。
    let mut sent = room.community_sent.lock().unwrap();
    for card in cards.iter().skip(*sent) {
        broadcast(
            room,
            EventOut::CommunityCard {
                card: format!("{:?}{:?}", card.suit, card.rank),
            },
        );
    }
    *sent = cards.len();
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

pub fn room_snapshot(room: &Arc<Room>, viewer: Option<u32>) -> String {
    let players = room.players.lock().unwrap().clone();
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

    // 手牌是私有信息：只有请求方按 player_id 指定自己时，才返回他自己那两张牌。
    let hole: Vec<String> = viewer
        .and_then(|viewer_id| {
            let viewer_ptr = players
                .iter()
                .find(|player| player.user().id() == viewer_id)
                .map(|player| Arc::as_ptr(player) as usize)?;
            let ctx = room.game.lock().unwrap().game_context();
            let ctx = ctx.lock().unwrap();
            let hands = ctx.get("hands").and_then(|value| {
                value.downcast_ref::<Arc<Mutex<HandsMap>>>()
            })?;
            let hands = hands.lock().unwrap();
            hands
                .get(&viewer_ptr)
                .map(|cards| {
                    cards
                        .iter()
                        .map(|card| format!("{:?}{:?}", card.suit, card.rank))
                        .collect()
                })
        })
        .unwrap_or_default();
    let hole_json: Vec<String> = hole.iter().map(|card| json_quote(card)).collect();
    let pot = read_pot(room);
    let turn = (*room.turn.lock().unwrap())
        .map(|id| id.to_string())
        .unwrap_or_else(|| "null".to_string());

    format!(
        "{{\"ok\":true,\"room_id\":{},\"game\":{},\"players\":[{}],\"pot\":{},\"turn\":{},\"hole\":[{}]}}",
        json_quote(&room.id),
        json_quote(&room.game_kind),
        player_json.join(","),
        pot,
        turn,
        hole_json.join(",")
    )
}
