# HTTP / WebSocket API

Base（开发环境）：前端经 Vite 代理访问 `/rooms`；后端默认监听 `0.0.0.0:3000`。
所有响应为 JSON，CORS `Access-Control-Allow-Origin: *`。

## HTTP

### `POST /rooms`

创建房间。

请求体：

```json
{ "game": "texas_holdem", "buy_in": 10 }
```

- `game`：`texas_holdem` | `compare_high`，缺省 `compare_high`
- `buy_in`：u32，缺省 10

响应：

```json
{ "ok": true, "room_id": "r-<timestamp>-<seq>" }
```

未知游戏返回 `400 { "ok": false, "error": { "code": "bad_game", "msg": "..." } }`。

### `GET /rooms/:id`

房间快照：

```json
{ "ok": true, "room_id": "r-...", "game": "texas_holdem",
  "players": [ { "id": 1, "name": "Alice", "token": 100 } ] }
```

不存在返回 `404`。

### `POST /rooms/:id/join`

```json
{ "player_id": 1, "name": "Alice" }
```

重复 `player_id` 返回 `400 join_failed`。

### `POST /rooms/:id/start`

请求体 `{}`。无玩家时返回 `400 start_failed`。

### `POST /rooms/:id/action`

```json
{ "player_id": 1, "action": "raise", "amount": 20 }
```

`action` ∈ `fold` | `call` | `raise`；`raise` 需要 `amount`。非法动作返回 `400 action_failed`。

## WebSocket

### `GET /rooms/:id/stream`

标准 WebSocket 握手（`Upgrade: websocket`）。连接建立时回放该房间已发生的全部事件，因此断线重连后前端状态可完整重建。

服务端推送帧（JSON，`type` 字段区分）：

| type | 字段 | 说明 |
|---|---|---|
| `PlayerJoined` | `player_id`, `name` | 玩家加入 |
| `PlayerLeft` | `player_id` | 玩家离开 |
| `GameStarted` | `room_id` | 开局 |
| `CommunityCard` | `card` | 公共牌（如 `HeartsAce`） |
| `ActionRequired` | `player_id`, `timeout_secs` | 轮到某玩家行动 |
| `PlayerAction` | `player_id`, `action`, `amount` | 玩家动作 |
| `GameFinished` | `winner_id`, `hand_desc`, `pot` | 结算 |
| `Error` | `code`, `msg` | 错误 |

前端 `src/api/ws.ts` 的 `subscribeRoom()` 负责握手、断线重连与 JSON 解析；`src/store/game.ts` 的 `applyEvent()` 按 `type` 更新状态。
