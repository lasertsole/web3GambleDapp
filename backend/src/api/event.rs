#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventOut {
    PlayerJoined {
        player_id: u32,
        name: String,
    },
    PlayerLeft {
        player_id: u32,
    },
    GameStarted {
        room_id: String,
    },
    CommunityCard {
        card: String,
    },
    ActionRequired {
        player_id: u32,
        timeout_secs: u32,
    },
    PlayerAction {
        player_id: u32,
        action: String,
        amount: Option<u32>,
        pot: u32,
    },
    GameFinished {
        winner_id: u32,
        hand_desc: String,
        pot: u32,
    },
    Error {
        code: String,
        msg: String,
    },
}

impl EventOut {
    pub fn to_json(&self) -> String {
        match self {
            EventOut::PlayerJoined { player_id, name } => format!(
                "{{\"type\":\"PlayerJoined\",\"player_id\":{},\"name\":{}}}",
                player_id,
                json_quote(name)
            ),
            EventOut::PlayerLeft { player_id } => {
                format!("{{\"type\":\"PlayerLeft\",\"player_id\":{}}}", player_id)
            }
            EventOut::GameStarted { room_id } => format!(
                "{{\"type\":\"GameStarted\",\"room_id\":{}}}",
                json_quote(room_id)
            ),
            EventOut::CommunityCard { card } => format!(
                "{{\"type\":\"CommunityCard\",\"card\":{}}}",
                json_quote(card)
            ),
            EventOut::ActionRequired {
                player_id,
                timeout_secs,
            } => format!(
                "{{\"type\":\"ActionRequired\",\"player_id\":{},\"timeout_secs\":{}}}",
                player_id, timeout_secs
            ),
            EventOut::PlayerAction {
                player_id,
                action,
                amount,
                pot,
            } => {
                let amount = match amount {
                    Some(value) => value.to_string(),
                    None => "null".to_string(),
                };
                format!(
                    "{{\"type\":\"PlayerAction\",\"player_id\":{},\"action\":{},\"amount\":{},\"pot\":{}}}",
                    player_id,
                    json_quote(action),
                    amount,
                    pot
                )
            }
            EventOut::GameFinished {
                winner_id,
                hand_desc,
                pot,
            } => format!(
                "{{\"type\":\"GameFinished\",\"winner_id\":{},\"hand_desc\":{},\"pot\":{}}}",
                winner_id,
                json_quote(hand_desc),
                pot
            ),
            EventOut::Error { code, msg } => format!(
                "{{\"type\":\"Error\",\"code\":{},\"msg\":{}}}",
                json_quote(code),
                json_quote(msg)
            ),
        }
    }
}

pub fn json_quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}
