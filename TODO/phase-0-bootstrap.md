# Phase 0 — 环境安装与编译修复

> 目标：`cargo build` 通过，`cargo run` 输出一副牌，前端脚本能跑。这是后续一切的前提。
> 预计工时：0.5 天。

---

## 0.1 安装 Rust 工具链

Windows + Git Bash 环境，用 rustup 安装。

```bash
# 下载 rustup-init（Windows 64 位）
# 方式 A：winget（推荐，PowerShell 里跑）
winget install Rustlang.Rustup

# 方式 B：手动下载
# https://win.rustup.rs/x86_64 → 保存为 rustup-init.exe → 双击运行
```

安装后重开终端验证：
```bash
rustc --version    # 期望 1.75+ 即可
cargo --version
```

> Rust 默认 MSVC 工具链需要 VS Build Tools。如果 build 报 `link.exe not found`，装 [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) 勾选 "Desktop development with C++"。或者切到 GNU 工具链：`rustup default stable-x86_64-pc-windows-gnu`（需 MinGW，Git Bash 自带的可能不够，建议装 MSYS2 的 mingw-w64）。

---

## 0.2 修复编译错误（3 处）

实测 `cd backend && cargo build` 会有以下错误（已逐个核对源码）：

### 错误 1：`game/mod.rs` 引用了不存在的模块 `game_stoke`

文件：`backend/src/game/mod.rs`

当前内容（共 8 行）：
```rust
pub mod game;
pub mod game_projects;
pub mod player;
pub mod game_rule;
pub mod game_item;
pub mod game_scheduler;
pub mod game_items;
mod game_stoke;        // ← 这一行引用的 game_stoke.rs / game_stoke/ 目录不存在
mod game_tokens;
```

处理：**删除 `mod game_stoke;` 这一行**（它是拼错的 "stake" 残留，且无对应文件）。如果后续 Phase 1/2 需要质押逻辑，会在 `game_tokens` 里实现，不复活这个名字。

修改后：
```rust
pub mod game;
pub mod game_projects;
pub mod player;
pub mod game_rule;
pub mod game_item;
pub mod game_scheduler;
pub mod game_items;
mod game_tokens;
```

### 错误 2：`game_tokens.rs` 构造函数元组/命名字段混用

文件：`backend/src/game/game_tokens/game_tokens.rs`

当前：
```rust
#[derive(Debug)]
pub struct GameTokens {
    target_game: GameProject,
    price_from_balance: u8,
}

impl GameTokens {
    pub fn new(target_game: GameProject, price_from_balance: u8) -> Self {
        GameTokens(target_game, price_from_balance)   // ← 结构体是命名字段，这里用了元组语法
    }
}
```

修改构造函数：
```rust
    pub fn new(target_game: GameProject, price_from_balance: u8) -> Self {
        GameTokens { target_game, price_from_balance }
    }
```

> 同时把字段改成 `pub`（后续 Phase 1/2 要读）：
> ```rust
> pub struct GameTokens {
>     pub target_game: GameProject,
>     pub price_from_balance: u8,
> }
> ```

### 错误 3（可能）：`game/mod.rs` 里 `mod game_tokens;` 是私有 mod

当前 `mod game_tokens;`（非 `pub`）。Phase 1 之前不需要外部访问，**暂不改动**。等 Phase 1 真要用时再改 `pub mod game_tokens;`。

---

## 0.3 修复前端拼写 bug

文件：`frontend/index.js`

当前：
```js
const wallet = new Keypair();
const publicKey = wallet._kepair.publicKey;   // ← _kepair 拼写错误，且 Keypair 没这个字段
const secretKey = wallet._kepair.secretKey;
```

`@solana/web3.js` 的 `Keypair` 直接暴露 `publicKey` / `secretKey`，无中间字段。修改为：
```js
const {
    Connection, PublicKey, clusterApiUrl, Keypair,
    LAMPORTS_PER_SOL,
} = require("@solana/web3.js");

const wallet = new Keypair();

console.log("pubkey:", wallet.publicKey.toBase58());
console.log("secret:", Buffer.from(wallet.secretKey).toString("base64"));
```

> 删掉未使用的 `Transaction`、`Account`（`Account` 在新版 web3.js 已废弃）。

---

## 0.4 跑通验证

```bash
# 后端
cd /d/selfProj/web3GambleDapp/backend
cargo build          # 期望零错误（警告可接受）
cargo run            # 期望打印 52 张牌的 Vec
```

预期 `cargo run` 输出形如：
```
[Card { suit: Spades, rank: Ace }, Card { suit: Spades, rank: Two }, ... ]
```

```bash
# 前端
cd /d/selfProj/web3GambleDapp/frontend
npm install          # 已有 package-lock.json，走 npmmirror
node index.js        # 期望打印一个 base58 公钥 + base64 私钥
```

---

## 0.5 可选：初始化 git

```bash
cd /d/selfProj/web3GambleDapp
git init
printf "node_modules/\ntarget/\n.idea/\n" > .gitignore
git add .
git commit -m "Phase 0: bootstrap — fixes compile errors, project builds and runs"
```

> 不是 git 仓库不影响后续开发，但 Phase 1 起建议有版本控制，方便回滚。

---

## 验收清单

- [ ] `rustc --version` 有输出
- [ ] `cd backend && cargo build` 零错误
- [ ] `cd backend && cargo run` 打印 52 张牌
- [ ] `cd frontend && node index.js` 打印 base58 公钥
- [ ] （可选）`git log` 有一条 Phase 0 提交

跑通后进入 [Phase 1](phase-1-first-game.md)。
