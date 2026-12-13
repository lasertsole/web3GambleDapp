# 架构与数据流

## 分层

```
┌──────────────────────────────────────────────┐
│ frontend (Vite + React + TS)                 │
│   App → RoomList / Table → components        │
│   store/game.ts (useSyncExternalStore)       │
│   api/client.ts (HTTP)  api/ws.ts (WS)       │
└───────────────┬──────────────────────────────┘
                │ REST + WebSocket（Vite proxy /rooms、/ws）
┌───────────────▼──────────────────────────────┐
│ backend (Rust, 零第三方依赖)                  │
│   api/server.rs   std::net HTTP/WS 手写       │
│   api/state.rs    AppState / Room / 广播      │
│   api/event.rs    EventOut 协议 + JSON        │
│   game/game.rs    状态机 (NotStarted/InProgress/Paused/Finished)
│   game/game_projects/{compare_high,texas_holdem_poker}.rs
│   game/game_items/poker/{deck,hand_rank}.rs   │
│   chain/{wallet,escrow,randomness}.rs 占位    │
└───────────────┬──────────────────────────────┘
                │ （Phase 4/6 尚未打通，当前为骨架）
┌───────────────▼──────────────────────────────┐
│ onchain (Anchor, devnet 骨架)                │
│   create_room / join_and_stake / settle      │
└──────────────────────────────────────────────┘
```

## 一局的生命周期（德州扑克）

1. `POST /rooms` 建桌 → `AppState::create_room` 绑定 `build_texas_holdem_rule_with_seed`。
2. 玩家 `POST /rooms/:id/join` → `join_room` 写入 `Room.players`。
3. `POST /rooms/:id/start` → `Game::player_join` + `game_start`：
   - 洗牌、给每个玩家发 2 张底牌（存入 `ctx["hands"]`）；
   - `ctx` 写入 `deck` / `community` / `hands` / `pot` / `round` 五个共享状态。
4. `game_progress` 按 `BettingRound` 推进：PreFlop→Flop（3 张）→Turn（1 张）→River（1 张）→Showdown；每次公共牌变化经 `broadcast_community` 推送 `CommunityCard` 事件。
5. `game_finish` 用 `evaluate_7` 从 7 张牌选最佳组合，平分 `pot` 给并列赢家。
6. 所有事件写入 `Room.events` 并经 `broadcast` 推给 WS 订阅者；新订阅者连接时回放全部历史事件。

## 关键不变量

- **共享状态类型一致**：写入 `game_context` 的可变状态必须以 `Arc<Mutex<T>>` 作为 `dyn Any` 的具体类型（见 `texas_holdem_poker.rs::shared`）。写入与读取的 downcast 类型必须一致，否则 `downcast_ref` 静默返回 None——本项目曾因此产生系统性缺陷，已修复并有回归测试覆盖。
- **状态机守卫**：`Game::translate_game_state` 用 `assert_eq!` 校验迁移前状态，非法迁移（如未开局就 pause）会 panic。
- **WS 事件可重放**：`Room.events` 是事件源，前端崩溃重连后靠回放恢复，不需要额外的状态快照协议。

## 已知限制

- `player_action` 目前是空实现；下注额度、行动超时、弃牌分池尚未真正接入状态机（API 层会广播动作事件，但不改变筹码）。
- `chain` 模块只做配置校验，不发起链上交易；合约未部署、未审计。
- `randomness.rs` 用 `DefaultHasher`，非密码学安全，禁止用于真实资金场景。
