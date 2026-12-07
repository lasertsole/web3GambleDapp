# Phase 3 — 网络化：HTTP/WebSocket API

> 目标：让前端能连上后端、开桌、加入、行动。从"单进程 demo"变成"客户端/服务端"。
> 前置：Phase 2 德州扑克规则可跑。
> 预计工时：2–3 天。

---

## 3.1 引入依赖

`backend/Cargo.toml`：
```toml
[dependencies]
rand = "0.8"
tokio = { version = "1", features = ["full"] }
axum = { version = "0.7", features = ["ws"] }
tower = "0.5"
tower-http = { version = "0.6", features = ["cors", "trace"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
uuid = { version = "1", features = ["v4"] }
tracing = "0.1"
tracing-subscriber = "0.3"
parking_lot = "0.12"        # 比 std Mutex 更顺手，可选
```

---

## 3.2 模块结构

```
backend/src/
├── main.rs                 # 改为 #[tokio::main] 启动 axum
├── api/
│   ├── mod.rs
│   ├── state.rs            # AppState（共享游戏调度器 + 事件总线）
│   ├── routes.rs           # 路由表
│   ├── rooms.rs            # 房间相关 HTTP handler
│   └── ws.rs               # WebSocket 升级与事件推送
├── game/...                # 已有
├── event/...               # 已有 Bus/Delegate，复用
```

---

## 3.3 共享状态

`backend/src/api/state.rs`：
```rust
use std::sync::Arc;
use std::collections::HashMap;
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::game::game::Game;
use crate::game::game_rule::GameRule;
use crate::event::bus::Bus;

pub struct Room {
    pub id: Uuid,
    pub game: Game,
    pub subscribers: Vec<tokio::sync::mpsc::Sender<EventOut>>,  // WS 推送通道
}

pub struct AppState {
    pub rooms: RwLock<HashMap<Uuid, Arc<RwLock<Room>>>>,
    pub bus: Bus,                         // 复用现有事件总线
}

impl AppState {
    pub fn new() -> Self {
        Self { rooms: RwLock::new(HashMap::new()), bus: Bus::new() }
    }
}
```

> 把 Phase 1/2 里的 `Arc<Mutex<...>>` 在异步上下文中替换为 `tokio::sync::RwLock` 或 `parking_lot::Mutex`。`std::sync::Mutex` 在 async 里持有跨 await 会出问题——`Game` 内部字段用的 `std::sync::Mutex` 要在**同步代码块**里拿锁、做事、释放，再回到 async。原则：handler 里 `.lock().unwrap()` 取出数据、做完逻辑、drop guard，然后再 await。

---

## 3.4 出站事件协议（WS 推给前端）

`backend/src/api/ws.rs`：
```rust
use serde::Serialize;

#[derive(Serialize, Clone)]
#[serde(tag = "type")]
pub enum EventOut {
    PlayerJoined   { player_id: u32, name: String },
    PlayerLeft     { player_id: u32 },
    GameStarted    { room_id: String },
    CommunityCard  { card: String },        // 如 "♠A"
    ActionRequired { player_id: u32, timeout_secs: u32 },
    PlayerAction   { player_id: u32, action: String, amount: Option<u32> },
    GameFinished   { winner_id: u32, hand_desc: String, pot: u32 },
    Error          { code: String, msg: String },
}
```

---

## 3.5 HTTP 路由

`backend/src/api/routes.rs`：
```rust
use axum::{Router, routing::{get, post}};
use crate::api::state::AppState;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/rooms",                 post(create_room))
        .route("/rooms/:id",             get(get_room))
        .route("/rooms/:id/join",        post(join_room))
        .route("/rooms/:id/start",       post(start_game))
        .route("/rooms/:id/action",      post(player_action))   // fold/call/raise
        .route("/rooms/:id/stream",      get(ws_upgrade))       // WebSocket
        .with_state(state)
}
```

### 请求/响应 DTO

```rust
#[derive(Deserialize)]
struct CreateRoomReq { game: String, buy_in: u32 }        // game = "texas_holdem"
#[derive(Serialize)]
struct CreateRoomResp { room_id: String }

#[derive(Deserialize)]
struct JoinReq   { player_id: u32, name: String }
#[derive(Deserialize)]
struct ActionReq { player_id: u32, action: String, amount: Option<u32> }
```

### Handler 草图（create_room 示例）

```rust
async fn create_room(
    State(st): State<Arc<AppState>>,
    Json(req): Json<CreateRoomReq>,
) -> impl IntoResponse {
    let rule = match req.game.as_str() {
        "texas_holdem" => build_texas_holdem_rule(),
        "compare_high" => build_compare_high_rule(),
        _ => return (StatusCode::BAD_REQUEST, "unknown game").into_response(),
    };
    let game_items = Arc::new(Mutex::new(Vec::new()));
    let game = Game::new(game_items, rule);
    let id = Uuid::new_v4();
    let room = Arc::new(RwLock::new(Room { id, game, subscribers: vec![] }));
    st.rooms.write().await.insert(id, room);
    (StatusCode::OK, Json(CreateRoomResp { room_id: id.to_string() })).into_response()
}
```

`player_action` handler 关键：解析 action → 在同步块里调 `room.game.player_action(player, action)` → 把产生的 `EventOut` 广播给所有 subscribers。

---

## 3.6 WebSocket 升级

```rust
async fn ws_upgrade(
    ws: WebSocketUpgrade,
    Path(room_id): Path<Uuid>,
    State(st): State<Arc<AppState>>,
) -> impl IntoResponse {
    let rooms = st.rooms.read().await;
    let room = rooms.get(&room_id).cloned();
    match room {
        Some(room) => ws.on_upgrade(move |socket| ws_handler(socket, room)),
        None => (StatusCode::NOT_FOUND).into_response(),
    }
}

async fn ws_handler(socket: WebSocket, room: Arc<RwLock<Room>>) {
    let (sender, mut receiver) = socket.split();
    let (tx, mut rx) = mpsc::channel::<Message>(32);

    // 注册 subscriber
    room.write().await.subscribers.push(tx);

    // 推送任务：rx → socket
    let push = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if sender.send(msg).await.is_err() { break; }
        }
    });
    // 接收任务：忽略入站（或处理 ping）
    while let Some(_msg) = receiver.next().await {}
    push.abort();
}
```

广播辅助函数：
```rust
async fn broadcast(room: &Arc<RwLock<Room>>, evt: &EventOut) {
    let json = serde_json::to_string(evt).unwrap();
    let subs = room.read().await.subscribers.clone();
    for tx in subs {
        let _ = tx.send(Message::Text(json.clone())).await;
    }
}
```

---

## 3.7 `GameRule` 回调如何触发广播

Phase 1/2 的回调闭包里只有 `Arc<Mutex<...>>` 状态，没有 WS 通道。两种接法：

**方案 A（推荐，Phase 3 用）**：把一个 `Arc<EventSender>`（mpsc Sender）塞进 `game_context`，回调里 `tx.try_send(EventOut::...)`。需要：
- `Game::new` 多加一个参数 `event_tx: Option<Arc<mpsc::Sender<EventOut>>>`，存进 game_context。
- 回调闭包从 ctx 取出 tx 发事件。
- handler 端有个后台 task 从 mpsc 接收，再 broadcast 给 subscribers。

**方案 B**：回调不直接发事件，handler 在调完 `game.player_action` 后主动读 `game_context` 拼事件广播。耦合更紧但改动小。

Phase 3 先用方案 B 跑通，方案 A 作为优化在 Phase 6 做。

---

## 3.8 `main.rs` 启动服务器

```rust
#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let state = Arc::new(AppState::new());
    let app = api::routes::router(state.clone());
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    tracing::info!("listening on :3000");
    axum::serve(listener, app).await.unwrap();
}
```

> Phase 2 的"跑一局德州扑克"main 函数挪到 `examples/full_game.rs`，用 `cargo run --example full_game` 调用，保留离线验证能力。

---

## 3.9 测试

`backend/tests/api.rs`（用 axum 的 `TestServer` 或直接 `reqwest`）：
```rust
#[tokio::test]
async fn full_flow_two_players() {
    // spawn app on ephemeral port
    // POST /rooms { game: "compare_high", buy_in: 10 }
    // POST /rooms/:id/join 两个玩家
    // POST /rooms/:id/start
    // GET /rooms/:id/stream (WS) 断言收到 GameStarted + GameFinished
    // 验证赢家筹码 +10
}
```

---

## 验收清单

- [ ] `cargo run` 启动 axum，监听 :3000
- [ ] curl 走完：建桌 → 两人 join → start → 收到结算事件
  ```bash
  curl -X POST localhost:3000/rooms -d '{"game":"compare_high","buy_in":10}' -H 'Content-Type: application/json'
  curl -X POST localhost:3000/rooms/<id>/join -d '{"player_id":1,"name":"A"}' -H 'Content-Type: application/json'
  curl -X POST localhost:3000/rooms/<id>/start
  # 用 wscat 看 WS：
  npx wscat -c ws://localhost:3000/rooms/<id>/stream
  ```
- [ ] `cargo test` 含 API 集成测试通过
- [ ] 并发两个 join 不死锁

跑通后进入 [Phase 4](phase-4-onchain-solana.md)。
