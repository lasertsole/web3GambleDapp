# Web3GambleDapp

> 状态：**开发原型（Phase 0–6 已推进）**。仅用于本地/开发网络工程验证，**不接收真实资金，禁止用于任何形式的真实赌博**。

一个从零重构的计划驱动项目：Rust 对局引擎 + 零依赖 HTTP/WebSocket API + Solana/Anchor 托管合约骨架 + Vite/React/TS 网页客户端。

## 目录结构

```
backend/     Rust 对局引擎与 API（零第三方依赖，std::net 手写 HTTP/WS）
frontend/    Vite + React 18 + TypeScript 网页客户端
onchain/     Anchor escrow 合约骨架（devnet 用，未部署主网）
TODO/        分阶段计划与 Sherry 运行时记录
docs/        架构 / API / 部署 / 安全文档
```

## 快速开始

### 后端

```bash
cargo build --manifest-path backend/Cargo.toml
cargo test  --manifest-path backend/Cargo.toml
cargo run   --manifest-path backend/Cargo.toml           # 启动 API，默认 0.0.0.0:3000
GAMBLE_ADDR=127.0.0.1:8080 cargo run --manifest-path backend/Cargo.toml
```

### 前端

```bash
cd frontend
npm install
npm run dev     # http://localhost:5173，/rooms 与 /ws 代理到 127.0.0.1:3000
npm run build
```

### 链上（仅 devnet）

```bash
cd onchain
anchor build    # 需要 solana / anchor CLI
```

## 当前能力

- **对局引擎**：`compare_high`（比大小）、`texas_holdem`（德州扑克，含 7 选 5 牌型评估与分池）
- **API**：`POST /rooms`、`GET /rooms/:id`、`POST /rooms/:id/{join,start,action}`、`GET /rooms/:id/stream`（WS 事件流，含历史回放）
- **前端**：房间创建/加入、牌桌渲染、WS 事件驱动状态更新、行动按钮（fold/call/raise）
- **合约**：`create_room` / `join_and_stake` / `settle` 骨架，带 authority 校验、防重复结算、买入上限

## 验证现状

- 后端测试：`api.rs` 2 + `compare_high.rs` 2 + `game_state.rs` 4 + `texas_holdem.rs` 8 = **16 passed / 0 failed**
- 曾发现并修复共享状态 `Any` downcast 系统性缺陷；Phase 6 补强测试由独立 Sherry Agent 通过 WebSocket 下发执行，详见 [`TODO/sherry-runtime-report.md`](TODO/sherry-runtime-report.md)
- 前端依赖安装受本机沙箱策略限制，已完成代码与静态类型自检；CI 中可完整安装验证

## 阻断项（上线前必须解决，当前均未执行）

1. **法律合规**：明确目标司法辖区；中国大陆禁止赌博，纯 SOL 结算也可能被认定违法。需法律意见书。
2. **合约安全**：第三方审计（Sec3 / Neodyme / Halborn）、settle 多签、upgrade authority 转多签、authority 私钥进 HSM/KMS。
3. **随机性**：当前 `randomness.rs` 用 `DefaultHasher`，非密码学安全，须替换为 VRF（如 Switchboard）。
4. **KYC / AML** 与限额、风险提示、未成年人保护。
5. **可观测性**：`tracing` / `prometheus` 指标与告警（Phase 6 计划项，尚未实现）。
6. **部署**：容器化 + 多副本 + 反向代理 TLS。

详见 [`docs/SECURITY.md`](docs/SECURITY.md)。Sherry 执行记录与证据见 [`TODO/sherry-runtime-report.md`](TODO/sherry-runtime-report.md)。

## 维护者

本项目由 **Sherry 开发完成**（桌面 Agent），从对局引擎、网络 API、链上骨架到网页客户端与测试记录均为其工作成果。见 [sherry_agent](https://github.com/lasertsole/sherry_agent)。

## 免责声明

本项目为工程原型，**不得用于真实资金赌博**。使用者需自行确保遵守所在地法律法规。作者与维护者不对任何非法使用承担责任。
