# Phase 6 — 生产化

> 目标：让项目从"devnet 能跑"变成"敢上线"。这不是一次性的阶段，而是在 Phase 4/5 完成后持续进行的工程化工作。
> 前置：Phase 5 前端可玩。
> 预计工时：持续。

---

## 6.1 测试体系

### 后端单元测试
- `backend/tests/` 已有 `compare_high.rs` / `texas_holdem.rs` / `api.rs`。
- 补覆盖率门槛：`cargo tarpaulin --workspace --out Html`，目标 ≥ 70%（核心 `game.rs` / `game_rule.rs` / `hand_rank.rs` ≥ 90%）。
- 关键场景：
  - 状态机非法迁移（如 NotStarted → game_pause 应 panic）
  - 玩家满桌（10 人）拒绝加入
  - 玩家行动超时（Timer 触发 fold）
  - 平局 split pot

### 合约测试
- `onchain/tests/` 覆盖：正常 settle、double settle、非 authority settle、金额不匹配、空房间 settle。
- fuzz 测试：用 `proptest` 生成随机 `winners/amounts` 组合，断言 `total == balance` 才通过。
- 安全清单（参考 [Anchor Security Checklist](https://book.anchor-lang.io/security_checks.html)）：
  - 所有 `init` 账户有 `space` 正确
  - `mut` 标注与实际写入一致
  - signer 检查到位
  - 没有 `owner` 检查缺失（`Account<'info, T>` 已自带）
  - 整数溢出用 `checked_*`

### 前端测试
- Vitest 单元：store 的 `applyEvent` 各分支。
- Playwright e2e：两个 context 模拟两人对战流程。

---

## 6.2 CI

GitHub Actions（项目目前不是 git 仓库，先 `git init` 再配）：

`.github/workflows/ci.yml`：
```yaml
name: CI
on: [push, pull_request]
jobs:
  backend:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - uses: Swatinem/rust-cache@v2
      - run: cargo fmt --check
      - run: cargo clippy --workspace -- -D warnings
      - run: cargo test --workspace
  onchain:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: Install Solana
        run: sh -c "$(curl -sSfL https://release.anza.xyz/v1.18.26/install)"
      - name: Install Anchor
        run: npm install -g @coral-xyz/anchor-cli@0.30.1
      - run: cd onchain && anchor test
  frontend:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: pnpm/action-setup@v3
      - run: cd frontend && pnpm install
      - run: cd frontend && pnpm exec tsc --noEmit
      - run: cd frontend && pnpm lint
      - run: cd frontend && pnpm build
```

---

## 6.3 可观测性

- 后端：`tracing` + `tracing-subscriber`（Phase 3 已引入）。结构化日志 JSON 输出。
- metrics：`prometheus` + `axum-prometheus` 中间件，暴露 `/metrics`。关键指标：
  - `rooms_active`
  - `games_in_progress`
  - `settle_tx_total` / `settle_tx_failed`
  - `ws_connections`
- 链上事件索引：用 [Solana Account Decoder](https://docs.solana.com/developing/clients/account-decoder) 或 Helius/Shyft 订阅 `Room` 账户变化，落库供审计。

---

## 6.4 安全加固

### 链上
- **room authority 私钥管理**：devnet 用环境变量；主网用 [Turnkey](https://turnkey.com/) 或 AWS KMS / HSM，绝不落盘明文。
- **settle 多签**：单一 authority 是单点信任。Phase 6 引入 2-of-3 多签（authority + 玩家代表 + 预言机），减少串谋风险。
- **可升级性**：Anchor 程序默认不可升级（program 的 upgrade authority）。决定是否保留升级权限；保留则需多签保护。
- **重入**：Solana 运行时本身防重入（`compute budget`），但 CPI 调用链要审查。
- **金额上限**：`buy_in` 链上校验上限（如 ≤ 10 SOL），防异常大额。

### 后端
- **限流**：`tower::limit::ConcurrencyLimit` + `tower_governor` 按 IP 限流。建桌 1/min，join 10/min。
- **DoS**：房间上限（active rooms ≤ 1000），单房玩家 ≤ 10，WS 连接总数上限。
- **反作弊**：
  - 玩家串通检测（多个账号同 IP / 同设备指纹）。
  - 异常行动模式（always fold 到特定玩家）。
  - 这些是后端启发式，不是链上 enforce。

### 随机性
- Phase 4 的 commit-reveal 已部署。Phase 6 升级到 Switchboard VRF：
  - `onchain` 引入 `switchboard-on-demand` SDK。
  - `game_start` 时请求 VRF 随机数，作为洗牌种子。
  - 链上记录 VRF 结果，玩家可验证。

---

## 6.5 部署

### 后端
```dockerfile
# backend/Dockerfile
FROM rust:1.80-slim AS builder
WORKDIR /app
COPY . .
RUN cargo build --release
FROM debian:bookworm-slim
COPY --from=builder /app/target/release/gambling /usr/local/bin/
EXPOSE 3000
CMD ["gambling"]
```

- 反向代理：nginx + TLS（Let's Encrypt）。
- 进程管理：systemd 或 k8s Deployment（≥ 2 副本，WS 需要 sticky session 或改用 Redis pubsub 共享订阅）。
- 配置：12-factor，环境变量注入。

### 合约
- `anchor build` → `anchor deploy --provider.cluster mainnet-beta`。
- 部署后**立即把 upgrade authority 转到多签**：
  ```bash
  solana program set-upgrade-authority <PROGRAM_ID> --new-upgrade-authority <MULTISIG_PDA>
  ```
- 程序地址记录在 `onchain/Anchor.toml` 和前端 `.env`。

### 前端
- `pnpm build` → 静态产物部署到 Vercel / Cloudflare Pages / S3+CloudFront。
- 环境变量：`VITE_PROGRAM_ID`、`VITE_RPC_URL`（mainnet）、`VITE_API_BASE`。

---

## 6.6 合规

> ⚠️ 这是上线前**必须**解决的，不是可选。

- **司法辖区**：明确目标用户所在国。中国大陆禁止赌博；美国各州差异大；部分国家需牌照（如马耳他 MGA、库拉索）。
- **KYC / AML**：若涉及法币出入金或大额，需接 KYC（Sumsub / Onfido）。纯 SOL 结算也可能被认定为赌博，仍需 KYC。
- **链上博彩牌照**：考虑拿库拉索 / 安提瓜等加密友好牌照。
- **风险提示**：UI 显著位置展示"赌博有风险""21+"等。
- **限额**：单局上限、日输赢上限、冷却期（连输后强制休息）。
- **隐私**：钱包地址是公开的，玩家钱包与链上身份关联——考虑是否需要临时钱包或隐私方案。

---

## 6.7 文档

- `README.md`：项目总览、架构图、本地开发 quickstart。
- `docs/architecture.md`：后端 / 链上 / 前端 数据流。
- `docs/api.md`：HTTP + WS 协议文档。
- `docs/deploy.md`：部署 runbook。
- `SECURITY.md`：漏洞披露流程。

---

## 验收清单（按上线门槛分级）

**最小上线（testnet 公开）**：
- [ ] CI 三段全绿
- [ ] 后端单测覆盖率 ≥ 70%
- [ ] 合约通过 Anchor 安全清单
- [ ] 监控 + 告警（prometheus → Alertmanager → 邮件/IM）
- [ ] 容器化 + 至少 2 副本

**主网上线**：
- [ ] 法律意见书（目标辖区合规）
- [ ] 合约第三方审计（Sec3 / Neodyme / Halborn）
- [ ] upgrade authority 转多签
- [ ] room authority 私钥进 HSM/KMS
- [ ] VRF 随机性上线
- [ ] KYC 接入（如适用）
- [ ] 风险提示 + 限额 UI

---

## 总结

| 阶段 | 上线门槛 |
|---|---|
| Phase 0–3 | 本地能玩，可演示 |
| Phase 4–5 | devnet 公开测试，邀请用户 |
| Phase 6 最小 | testnet 公开，小范围真实用户 |
| Phase 6 主网 | 法律 + 审计 + 多签 + KMS 全部到位 |

**不要跳过审计和法律意见直接上主网**——博彩类 dapp 是监管重点对象，违规后果严重。
