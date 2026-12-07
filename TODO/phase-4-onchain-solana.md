# Phase 4 — 链上质押与结算（Solana）

> 目标：让"筹码"真正有价值——玩家上链质押 SOL，结算时链上转账。这是"web3"名副其实的关键一步。
> 前置：Phase 3 网络层可用。
> 预计工时：4–6 天。

> ⚠️ **法律风险**：链上博彩在多数司法辖区受严格监管或违法。本阶段**默认只在 devnet/testnet 验证**。主网部署前必须有法律意见，见 Phase 6 合规章节。

---

## 4.1 安装工具链

```bash
# Solana CLI（v1.18+，适配 Anchor 0.30）
# Windows 推荐 sh -c 安装（Git Bash 里跑）：
sh -c "$(curl -sSfL https://release.anza.xyz/v1.18.26/install)"

# 或手动下载：https://github.com/anza-xyz/agave/releases → 选 windows 版
# 解压后把 bin 加到 PATH

solana --version    # 期望 1.18+

# Anchor（需要 npm 装它，Anchor CLI 是 npm 包）
npm install -g @coral-xyz/anchor-cli@0.30.1

# Anchor 还依赖 avm（Anchor Version Manager）
npm install -g @coral-xyz/avm
anchor --version    # 期望 0.30+

# 切到 devnet
solana config set --url https://api.devnet.solana.com
solana config set --keypair ~/.config/solana/devnet-authority.json
# 生成一个新的 authority keypair：
solana-keygen new -o ~/.config/solana/devnet-authority.json
# 空投一些 SOL（devnet 限频）：
solana airdrop 2
```

---

## 4.2 合约目录结构

在项目根新建 Anchor workspace（与 `backend/` `frontend/` 平级）：

```
web3GambleDapp/
├── backend/
├── frontend/
└── onchain/
    ├── Anchor.toml
    ├── Cargo.toml                 # workspace 根
    └── programs/
        └── gamble_escrow/
            ├── Cargo.toml
            ├── Xargo.toml
            └── src/
                └── lib.rs
```

初始化命令：
```bash
mkdir onchain && cd onchain
anchor init gamble_escrow --no-git
```

`Anchor.toml`：
```toml
[provider]
cluster = "Localnet"        # Phase 4.6 切 Devnet
wallet = "~/.config/solana/devnet-authority.json"

[programs.localnet]
gamble_escrow = "EscRow11111111111111111111111111111111111111"   # 占位 program id

[programs.devnet]
gamble_escrow = "<同上>"
```

> `anchor init` 会生成 program id；用 `anchor keys list` 拿到真实地址后回填。

---

## 4.3 合约设计：托管 + 结算

**核心思路**：玩家 join 房间时，把 SOL 质押进一个 PDA（program-derived address）托管账户；游戏结束 `settle` 把 PDA 里的 SOL 按 `winners + amounts` 分配出去。后端作为 room authority 签名 `settle`。

> 不在链上实现完整扑克逻辑——牌局在后端跑（链下计算），链上只负责"钱"的托管与按权威结果分配。这是赌场类 dapp 的常见架构（链上验证成本太高）。**代价**：玩家需信任 room authority 不作弊。Phase 6 用 VRF + 多签缓解。

### `lib.rs` 合约骨架

```rust
use anchor_lang::prelude::*;
use anchor_lang::solana_program::system_program;

declare_id!("EscRow11111111111111111111111111111111111111");

#[program]
pub mod gamble_escrow {
    use super::*;

    /// 创建房间 + 托管账户（玩家质押 SOL 进 PDA）
    pub fn create_room(ctx: Context<CreateRoom>, room_id: [u8; 32], buy_in: u64) -> Result<()> {
        let room = &mut ctx.accounts.room;
        room.authority = ctx.accounts.authority.key();
        room.room_id = room_id;
        room.buy_in = buy_in;
        room.balance = 0;
        room.settled = false;
        room.players = vec![];          // 限制在 10 以内，避免账户体积超限
        Ok(())
    }

    /// 玩家加入并质押
    pub fn join_and_stake(ctx: Context<JoinStake>, room_id: [u8; 32]) -> Result<()> {
        let room = &mut ctx.accounts.room;
        require!(!room.settled, EscrowError::AlreadySettled);
        require!(ctx.accounts.player.lamports >= room.buy_in, EscrowError::InsufficientFunds);

        // 转 SOL 从 player → room PDA
        let cpi = system_program::transfer(
            &ctx.accounts.player.to_account_info(),
            &ctx.accounts.room.to_account_info(),
            room.buy_in,
        )?;
        anchor_lang::solana_program::program::invoke_signed(
            &cpi,
            &[
                ctx.accounts.player.to_account_info(),
                ctx.accounts.room.to_account_info(),
                ctx.accounts.system_program.to_account_info(),
            ],
            &[],
        )?;

        room.balance += room.buy_in;
        room.players.push(ctx.accounts.player.key());
        Ok(())
    }

    /// 结算：authority 签名，把余额按 amounts 分给 winners
    pub fn settle(ctx: Context<Settle>, winners: Vec<Pubkey>, amounts: Vec<u64>) -> Result<()> {
        let room = &mut ctx.accounts.room;
        require!(!room.settled, EscrowError::AlreadySettled);
        require_keys_eq!(room.authority, ctx.accounts.authority.key(), EscrowError::NotAuthority);
        require!(winners.len() == amounts.len(), EscrowError::LengthMismatch);
        let total: u64 = amounts.iter().sum();
        require!(total == room.balance, EscrowError::AmountMismatch);

        // 给每个 winner 转 SOL（从 PDA）
        let room_seeds = &[b"room", &room.room_id, &[ctx.bumps.room]];
        let signer_seeds = &[&room_seeds[..]];
        for (winner, amount) in winners.iter().zip(amounts.iter()) {
            **ctx.accounts.room.to_account_info().try_borrow_mut_lamports()? -= *amount;
            // 找到对应的 winner account... 这里简化，实际需要把 winners 作为剩余账户传入
        }
        room.settled = true;
        Ok(())
    }
}

#[derive(Accounts)]
pub struct CreateRoom<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,
    #[account(
        init,
        payer = authority,
        space = 8 + 32 + 32 + 8 + 8 + 1 + 4 + 32*10,   // discriminator + 字段
        seeds = [b"room", &room_id],
        bump,
    )]
    pub room: Account<'info, Room>,
    #[account(address = system_program::ID)]
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct JoinStake<'info> {
    #[account(mut)]
    pub player: Signer<'info>,
    #[account(mut, seeds = [b"room", &room_id], bump)]
    pub room: Account<'info, Room>,
    #[account(address = system_program::ID)]
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct Settle<'info> {
    pub authority: Signer<'info>,
    #[account(mut, seeds = [b"room", &room_id], bump)]
    pub room: Account<'info, Room>,
}

#[account]
pub struct Room {
    pub authority: Pubkey,
    pub room_id: [u8; 32],
    pub buy_in: u64,
    pub balance: u64,
    pub settled: bool,
    pub players: Vec<Pubkey>,
}

#[error_code]
pub enum EscrowError {
    #[msg("Room already settled")]
    AlreadySettled,
    #[msg("Not room authority")]
    NotAuthority,
    #[msg("Length mismatch")]
    LengthMismatch,
    #[msg("Amount does not match balance")]
    AmountMismatch,
    #[msg("Insufficient funds")]
    InsufficientFunds,
}
```

> **实现细节**：`settle` 里给多个 winner 转 SOL 最干净的做法是把 `winners` 的账户作为 `remaining_accounts` 传入（`ctx.remaining_accounts`），逐个 `**to.try_borrow_mut_lamports()? += amount`。上面骨架简化了，落地时按 remaining_accounts 实现。

---

## 4.4 后端集成 Solana 客户端

`backend/Cargo.toml` 追加：
```toml
solana-sdk = "1.18"
solana-client = "1.18"
anchor-client = "0.30"
bs58 = "0.5"
```

新建 `backend/src/chain/mod.rs`：
```rust
pub mod escrow;
pub mod wallet;
```

`backend/src/chain/wallet.rs`：
```rust
use solana_sdk::signer::keypair::Keypair;
use std::env;

/// room authority 私钥，从环境变量加载（base58 数组格式）
pub fn authority() -> Keypair {
    let sk = env::var("GAMBLE_AUTHORITY_KEY").expect("GAMBLE_AUTHORITY_KEY not set");
    let bytes: [u8; 64] = bs58::decode(&sk).into_vec().unwrap().try_into().unwrap();
    Keypair::from_bytes(&bytes).expect("invalid authority keypair")
}
```

`backend/src/chain/escrow.rs`：
```rust
use anchor_client::{Client, Cluster, Program};
use solana_sdk::pubkey::Pubkey;
use solana_sdk::system_program;

pub struct EscrowClient {
    program: Program,
    room_authority: Keypair,
}

impl EscrowClient {
    pub fn new(rpc_url: &str, program_id: Pubkey, authority: Keypair) -> Self { ... }

    pub fn create_room(&self, room_id: [u8;32], buy_in: u64) -> Result<Pubkey> { ... }
    pub fn join_and_stake(&self, player: &Keypair, room_id: [u8;32]) -> Result<()> { ... }
    pub fn settle(&self, winners: Vec<Pubkey>, amounts: Vec<u64>) -> Result<()> { ... }
}
```

---

## 4.5 接入 `GameRule::game_finish`

在 Phase 3 的 `game_finish` 回调里，确定 winners/amounts 后调 `escrow.settle`：

```rust
let game_finish: GameCB = Arc::new(move |players, _items, ctx| {
    // ... 算出 winners + amounts（同 Phase 2）...

    if let Some(escrow) = ctx.get("escrow").and_then(|v| v.downcast_ref::<Arc<EscrowClient>>()) {
        let room_id = ctx.get("room_id").unwrap().downcast_ref::<[u8;32]>().unwrap();
        escrow.settle(room_id, winners.clone(), amounts.clone())
            .expect("on-chain settle failed");
    }
});
```

> `escrow` 和 `room_id` 在 `create_room` HTTP handler 里注入到 `game_context`。

---

## 4.6 随机性：洗牌不能后端明文决定

链下跑的牌局，玩家无法验证牌序是否被操纵。两种缓解（按复杂度递增）：

**最小方案（Phase 4 先用）**：commit-reveal
1. `game_start` 时，后端生成 `seed_server`，把 `hash(seed_server)` 上链/广播。
2. 每个玩家提交 `seed_player`（明文）。
3. 洗牌种子 = `seed_server XOR seed_player_1 XOR ...`，所有玩家验证 hash 一致。
4. 局结束后 `seed_server` reveal，所有人可复现洗牌。

**进阶方案（Phase 6）**：用 Switchboard VRF 或 Chainlink VRF on Solana 拿随机数。集成成本较高。

Phase 4 实现 commit-reveal 即可：
- `backend/src/game/game_items/poker/deck.rs` 加 `shuffle_with_seed(seed: [u8;32])`。
- `game_start` 回调：生成 `seed_server`，广播 `hash`，收集 `seed_player`，组合后洗牌。

---

## 4.7 测试

### Anchor 测试 `onchain/tests/gamble_escrow.ts`

```typescript
import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { GambleEscrow } from "../target/types/gamble_escrow";
import assert from "assert";

describe("gamble_escrow", () => {
  it("creates room and stakes", async () => {
    // create_room, join_and_stake by 2 players, verify room.balance == 2*buy_in
  });
  it("settles to winner", async () => {
    // settle with [winner], [balance], verify winner lamports increased
  });
  it("rejects double settle", async () => { /* expect thrown */ });
  it("rejects non-authority settle", async () => { /* expect thrown */ });
  it("rejects amount mismatch", async () => { /* expect thrown */ });
});
```

```bash
cd onchain
anchor test                # 默认 localnet，会启动 validator
```

### 后端集成测试
- devnet 上：两玩家各质押 0.01 SOL → 一局结束 → 赢家余额正确增加。
- `solana logs <room-pda>` 看到 settle 事件。

---

## 4.8 devnet 验证流程

```bash
# 1. 部署合约到 devnet
cd onchain
anchor build
anchor deploy --provider.cluster devnet

# 2. 后端配环境变量
export GAMBLE_RPC_URL=https://api.devnet.solana.com
export GAMBLE_PROGRAM_ID=<部署后的 program id>
export GAMBLE_AUTHORITY_KEY=<base58 私钥>

# 3. 启后端
cd ../backend && cargo run

# 4. 跑一局，看链上结算
curl -X POST localhost:3000/rooms -d '{"game":"compare_high","buy_in":10000000}' -H 'Content-Type: application/json'
# join 两人，start
solana confirm <settle tx signature>
```

---

## 验收清单

- [ ] `solana --version` / `anchor --version` 有输出
- [ ] `anchor test`（localnet）全绿
- [ ] devnet 上部署成功，program id 记录在 `onchain/Anchor.toml`
- [ ] 两玩家各质押 0.01 SOL 跑完一局，赢家余额正确（`solana balance <winner>`）
- [ ] commit-reveal 洗牌：玩家能复现牌序（提供工具脚本 `verify_shuffle.js`）
- [ ] 重试 settle 应失败（防重复结算）

跑通后进入 [Phase 5](phase-5-frontend.md)。
