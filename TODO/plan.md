# web3GambleDapp 落地计划

> 起点：一个"架构草图阶段"的玩具 demo。后端用 Rust 搭了通用游戏框架骨架（状态机、回调规则、泛型定时器、事件总线），但没有任何游戏被真正实现；前端只有 18 行 Solana keypair 测试；链上部分为零；`Cargo.toml` 零依赖。
>
> 目标：把它从"打印一副牌"推进到"最小可运行的一局 web3 博彩游戏"，再逐步走向生产可用。

---

## 现状关键事实

| 维度 | 现状 |
|---|---|
| 后端总代码量 | ~928 行 Rust，集中在 `game.rs`(360) / `game_rule.rs`(126) / `timer.rs`(105) / `poker.rs`(74) / `player.rs`(54) |
| `main.rs` | 仅 `println!("{:?}", get_all_cards())`，调度器调用被注释 |
| 空文件 | `game_items/mod.rs`、`poker/mod.rs`、`game_tokens/mod.rs`、`timer/mod.rs`、`user/mod.rs`、`event/mod.rs`(只有两行 re-export) |
| 真正桩代码 | `texas_holdem_poker.rs`(3行)、`game_project.rs`(3行)、`game_item.rs`(4行) |
| 已有 API | `Game` 提供 `player_join/player_leave/game_start/pause/resume/progress/finish/wait_start` 全套状态机方法 |
| 已知编译错误 | `game_tokens.rs` 构造函数写成 `GameTokens(target_game, price_from_balance)`（元组语法），但结构体是命名字段——编译不过 |
| 前端 | `index.js` 18 行，且有拼写 bug：`wallet._kepair`（应为 `.publicKey` 直接访问） |
| 依赖 | 后端 `[dependencies]` 为空；前端仅 `@solana/web3.js` |
| 工程要素 | 无测试、无 CI、无合约、无 README、无配置 |

---

## Phase 0 — 让它能编译、能跑起来

**目标**：项目 `cargo build` 通过，`cargo run` 输出有意义内容，前端脚本能正常执行。这是后续一切的前提。

**改动**：
- `backend/src/game/game_tokens/game_tokens.rs`：修正构造函数语法（命名字段 vs 元组）。
- `backend/src/game/game_tokens/mod.rs`、`game_items/mod.rs`、`poker/mod.rs`、`timer/mod.rs`、`user/mod.rs`：补 `pub mod xxx;` re-export 或 `pub use ...`，消除空 mod 警告。
- `backend/src/main.rs`：保留 `get_all_cards()` 打印作为烟雾测试，同时取消注释 `GLOBAL_GAMES_SCHEDULER` 的引用（需要先把 `GamesScheduler` 改成可实例化——当前 `new` 是 `pub(self)` 私有的，且没有 `GLOBAL_GAMES_SCHEDULER` 全局变量，需补一个 `lazy_static`/`OnceLock` 单例或先在 main 里直接 `new`）。
- `frontend/index.js`：修复 `wallet._kepair` → 直接 `wallet.publicKey` / `wallet.secretKey`。

**验收**：
- `cd backend && cargo build` 零错误（警告可接受）。
- `cargo run` 打印 52 张牌 + 一个空的 `GamesScheduler` 实例。
- `cd frontend && node index.js` 打印一对合法的 base58 公钥/私钥。

---

## Phase 1 — 第一个真实可运行的游戏：单人 vs 庄家"比大小"

**目标**：用已有的 `Game` 状态机 + `GameRule` 回调框架，**端到端跑完一局**最简单的博彩游戏。证明骨架真的能驱动逻辑，而不是只有壳。

选"比大小"而非直接上德州扑克的原因：逻辑足够简单（一张牌定胜负），能把注意力放在"接通框架"上，而不是"扑克规则正确性"上。

**改动**：
- 新建 `backend/src/game/game_projects/compare_high.rs`：实现一个具体的 `GameRule` 构造函数 `build_compare_high_rule()`，填入 16 个回调闭包：
  - `compare`：比两张 `Card` 的 `Rank`。
  - `allocate`：赢家拿走双方质押筹码（更新 `Player.token`）。
  - `game_start`：从牌堆发两张牌进 `game_item`。
  - `game_finish`：结算，发事件。
  - 其余（pause/resume/wait_start/timeout 等）先给空实现或最小实现。
- 新建 `backend/src/game/game_projects/mod.rs` 补 `pub mod compare_high;`。
- 改写 `main.rs`：构造 2 个 `User` → 2 个 `Player`（一个 Player、一个 Dealer）→ 构造 `GameRule`（用 `'static` 生命周期，可能需要 `Box::leak` 或改成 `Arc<GameRule>`，见下方技术决策）→ 构造 `Game` → `player_join` → `game_start` → `game_progress` → `game_finish`，打印最终筹码结果。

**技术决策（必须解决）**：
- `Game::new` 当前签名是 `game_rule: &'static mut GameRule`。`'static mut` 在 main 里基本无法安全构造。建议把 `GameRule` 字段改成 `Arc<GameRule>`（不可变共享），回调内部用 `Arc<Mutex<...>>` 修改状态。这一改动会牵动 `game.rs` 多处，但能彻底消除 `'static mut` 这个反模式。
- `Player.user: &'static User`、`Player.game_item: &'static Vec<...>` 同理改为 `Arc`。

**验收**：
- `cargo run` 跑完一局，输出类似：`玩家A 牌:♠A  庄家牌:♦10  → 玩家A 胜，筹码 +X`。
- 至少 1 个单元测试：构造确定性的牌序，断言胜负与结算正确。

---

## Phase 2 — 德州扑克规则实现

**目标**：填充 `texas_holdem_poker.rs`，让框架能跑一局真正的多回合扑克。

**改动**：
- `backend/src/game/game_items/poker/poker.rs`：补 `shuffle`（用 `rand` crate）、`deal`、手牌评估函数（识别高牌/对子/两对/三条…皇家同花顺）。
- `backend/src/game/game_projects/texas_holdem_poker.rs`：实现 `build_texas_holdem_rule()`，覆盖翻牌前/翻牌/转牌/河牌四轮下注流程，复用 `Timer` 做玩家行动超时。
- `Cargo.toml`：引入 `rand`。
- 新建 `backend/tests/texas_holdem.rs`：覆盖手牌评估各档位、典型牌局胜负。

**验收**：
- `cargo test` 全绿。
- `cargo run` 跑 4 人桌一局，输出每轮公共牌、玩家行动、最终赢家与牌型。

---

## Phase 3 — 网络化：HTTP/WebSocket API

**目标**：让前端能连上后端、开桌、加入、行动。从"单进程 demo"变成"客户端/服务端"。

**改动**：
- `Cargo.toml`：引入 `tokio`、`axum`（或 `actix-web`）、`serde`、`serde_json`、`uuid`。
- 新建 `backend/src/api/mod.rs`、`server.rs`：
  - `POST /rooms` 建桌（返回 room_id）
  - `POST /rooms/:id/join` 加入
  - `WS /rooms/:id/stream` 实时推送公共牌/玩家行动/结算
  - `POST /rooms/:id/action` 玩家行动（fold/call/raise）
- 把 `GamesScheduler` 包进 `Arc<Mutex<...>>` 或 `tokio::sync::RwLock` 作为共享状态；`Game` 的状态机方法被 HTTP handler 驱动，并通过 `event::Bus` 把状态变更广播到 WebSocket。
- `main.rs` 改成 `#[tokio::main]` 启动 axum。

**验收**：
- 用 `wscat` 或 curl 走完：建桌 → 两人加入 → start → 各自 action → 收到结算事件。
- 前端（暂时用 Node 脚本）能连 WS 收到事件流。

---

## Phase 4 — 链上质押与结算（Solana）

**目标**：让"筹码"真正有价值——玩家上链质押 SOL，结算时链上转账。这是"web3"名副其实的关键一步。

**改动**：
- 选型：用 [Anchor](https://www.anchor-lang.com/) 写 Solana 程序，新建 `onchain/` 目录（Anchor workspace）。
- 合约 `onchain/programs/gamble_escrow`：
  - `create_room(room_id, buy_in)`：玩家存 SOL 进 PDA escrow。
  - `settle(room_id, winners[], amounts[])`：后端作为权威（或用多签/预言机）签名，从 escrow 分配给赢家。
  - 关键安全点：`settle` 的签名权限、可升级性、重入、金额校验。
- 后端集成：`backend` 引入 `solana-sdk`、`solana-client`，在 `game_finish` 回调里调用 `settle`。需要一个后端持有的签名者（room authority），私钥管理走环境变量/KMS。
- 随机性：扑克洗牌不能在后端明文决定（会被怀疑作弊）。引入 Switchboard/Chainlink VRF，或至少把牌序的 seed 上链/可验证。

**验收**：
- devnet 上：两玩家各质押 0.01 SOL → 一局结束 → 赢家账户余额正确增加。
- `solana logs` 能看到 settle 事件。
- 单元测试 + Anchor 测试套件覆盖：正常结算、金额不足、重复 settle 应失败。

**⚠️ 风险提示**：链上博彩在多数司法辖区受监管或违法。结算逻辑上线前必须有法律意见，主网部署需谨慎。本计划默认仅在 devnet/testnet 验证。

---

## Phase 5 — 前端 UI

**目标**：一个能玩的网页客户端。

**改动**：
- 选型：Vite + React + TypeScript（或 Vue3），钱包适配用 `@solana/wallet-adapter-react`。
- 页面：连接钱包 → 列表房间 → 加入/创建 → 牌桌（公共牌区、玩家位、筹码、行动按钮）→ 实时 WS 同步。
- 复用现有 `@solana/web3.js`；扩展 `package.json`。
- 链上质押按钮：调 Anchor 合约的 `create_room`/`join`。

**验收**：
- 两个浏览器窗口 + Phantom 钱包，devnet 上跑完一局，UI 与链上状态一致。

---

## Phase 6 — 生产化

**目标**：可上线。这部分只在前面阶段完成后展开。

- 测试：后端单元 + 集成覆盖率；合约安全审计或至少 Anchor 安全清单。
- CI：GitHub Actions，`cargo fmt --check` / `cargo clippy -D warnings` / `cargo test` / `anchor test` / 前端 `tsc + lint + build`。
- 可观测：`tracing` 日志、metrics、链上事件索引。
- 安全：随机数来源、room authority 私钥管理、DoS 防护（限流/房间上限）、anti-collusion（多人串通）。
- 部署：后端 Docker + 反向代理；合约 mainnet/beta 部署脚本；前端静态托管。
- 合规： jurisdictions 检查、KYC 接入（如需）、风险提示与限额。

---

## 推荐执行顺序与里程碑

| 阶段 | 工作量估计 | 产出可演示点 |
|---|---|---|
| Phase 0 | 0.5 天 | "它能 build/跑" |
| Phase 1 | 1.5–2 天 | "框架跑通了一局比大小" |
| Phase 2 | 3–5 天 | "跑通一局德州扑克" |
| Phase 3 | 2–3 天 | "浏览器/curl 能远程开桌对战" |
| Phase 4 | 4–6 天 | "devnet 上真金白银结算" |
| Phase 5 | 3–5 天 | "网页上能玩" |
| Phase 6 | 持续 | "敢上线" |

**第一个值得停下来的检查点**是 Phase 1：它要么证明这个 `Arc<Mutex>` + 回调 + `'static` 的架构真的能驱动一局游戏，要么暴露需要重构的根本问题。在 Phase 1 之前不要往下铺更多东西。
