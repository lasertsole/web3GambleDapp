# Phase 5 — 前端 UI

> 目标：一个能玩的网页客户端：连钱包 → 开桌/加入 → 牌桌 → 实时对战 → 链上结算可见。
> 前置：Phase 3 API + Phase 4 合约可用。
> 预计工时：3–5 天。

---

## 5.1 技术选型

- **构建**：Vite + React 18 + TypeScript
- **钱包适配**：`@solana/wallet-adapter-react` + `@solana/wallet-adapter-wallets`（Phantom 为主）
- **链交互**：`@solana/web3.js`（已有）+ `@coral-xyz/anchor`（调合约 IDL）
- **状态**：Zustand（轻量，比 Redux 适合这个体量）
- **样式**：Tailwind CSS（牌桌布局快）
- **包管理**：pnpm（环境已有 10.9）

---

## 5.2 目录结构

把现有 `frontend/`（只有 `index.js`）改造为 Vite 项目：

```
frontend/
├── package.json
├── vite.config.ts
├── tsconfig.json
├── tailwind.config.js
├── index.html
└── src/
    ├── main.tsx
    ├── App.tsx
    ├── api/
    │   ├── client.ts          # HTTP 客户端
    │   └── ws.ts              # WebSocket 订阅
    ├── chain/
    │   ├── escrow.ts          # Anchor 合约调用封装
    │   └── idl.json           # 从 onchain/target/idl/ 复制
    ├── store/
    │   └── game.ts            # Zustand store
    ├── components/
    │   ├── WalletButton.tsx
    │   ├── RoomList.tsx
    │   ├── Table.tsx          # 牌桌主区
    │   ├── PlayerSeat.tsx
    │   ├── CommunityCards.tsx
    │   └── ActionPanel.tsx    # fold/call/raise 按钮
    └── hooks/
        ├── useRoom.ts
        └── useWalletBalance.ts
```

---

## 5.3 初始化命令

```bash
cd frontend
# 备份旧的 index.js（保留作参考）
mv index.js legacy-keypair-test.js

# 用 Vite 模板重建
pnpm create vite@latest . --template react-ts
pnpm install

# 核心依赖
pnpm add @solana/web3.js @solana/wallet-adapter-react @solana/wallet-adapter-react-ui \
         @solana/wallet-adapter-wallets @coral-xyz/anchor
pnpm add zustand
pnpm add -D tailwindcss postcss autoprefixer
pnpm dlx tailwindcss init -p
```

`frontend/package.json` 关键脚本：
```json
{
  "scripts": {
    "dev": "vite",
    "build": "tsc && vite build",
    "preview": "vite preview"
  }
}
```

`vite.config.ts`（开发代理后端）：
```typescript
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

export default defineConfig({
  plugins: [react()],
  server: {
    port: 5173,
    proxy: {
      '/rooms': 'http://localhost:3000',
      '/ws': { target: 'ws://localhost:3000', ws: true },
    },
  },
});
```

---

## 5.4 钱包连接

`src/main.tsx`：
```tsx
import React from 'react';
import ReactDOM from 'react-dom/client';
import { ConnectionProvider, WalletProvider } from '@solana/wallet-adapter-react';
import { WalletModalProvider } from '@solana/wallet-adapter-react-ui';
import { PhantomWalletAdapter } from '@solana/wallet-adapter-wallets';
import App from './App';

const endpoint = 'https://api.devnet.solana.com';
const wallets = [new PhantomWalletAdapter()];

ReactDOM.createRoot(document.getElementById('root')!).render(
  <ConnectionProvider endpoint={endpoint}>
    <WalletProvider wallets={wallets} autoConnect>
      <WalletModalProvider>
        <App />
      </WalletModalProvider>
    </WalletProvider>
  </ConnectionProvider>
);
```

`src/components/WalletButton.tsx`：用 `@solana/wallet-adapter-react-ui` 的 `<WalletMultiButton />`。

---

## 5.5 API 客户端 + WS

`src/api/client.ts`：
```typescript
const BASE = '/rooms';   // 走 vite proxy

export async function createRoom(game: string, buyIn: number) {
  const r = await fetch(`${BASE}`, {
    method: 'POST', headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ game, buy_in: buyIn }),
  });
  return r.json() as Promise<{ room_id: string }>;
}

export async function joinRoom(roomId: string, playerId: number, name: string) { /* POST /rooms/:id/join */ }
export async function startGame(roomId: string) { /* POST /rooms/:id/start */ }
export async function playerAction(roomId: string, playerId: number, action: string, amount?: number) { /* POST /rooms/:id/action */ }
```

`src/api/ws.ts`：
```typescript
export function subscribeRoom(roomId: string, onEvent: (e: any) => void) {
  const ws = new WebSocket(`ws://localhost:3000/rooms/${roomId}/stream`);
  ws.onmessage = (msg) => onEvent(JSON.parse(msg.data));
  return () => ws.close();
}
```

---

## 5.6 合约调用封装

`src/chain/escrow.ts`：
```typescript
import { Program, AnchorProvider, BN } from '@coral-xyz/anchor';
import { PublicKey, SystemProgram, Keypair } from '@solana/web3.js';
import idl from './idl.json';

const PROGRAM_ID = new PublicKey(import.meta.env.VITE_PROGRAM_ID);

export function getProgram(provider: AnchorProvider): Program {
  return new Program(idl as any, provider);
}

/// 玩家质押：调 join_and_stake，附带 buy_in SOL
export async function stake(program: Program, player: any, roomId: Uint8Array, buyIn: number) {
  const [roomPda] = PublicKey.findProgramAddressSync([Buffer.from('room'), Buffer.from(roomId)], PROGRAM_ID);
  const tx = await program.methods
    .joinAndStake(Array.from(roomId))
    .accounts({
      player: player.publicKey,
      room: roomPda,
      systemProgram: SystemProgram.programId,
    })
    .instruction();
  // 钱包适配器发送
}
```

> `idl.json` 从 `onchain/target/idl/gamble_escrow.json` 复制过来。每次合约改动后同步。

---

## 5.7 牌桌 UI

`src/components/Table.tsx`（结构草图）：
```tsx
function Table() {
  const { room, community, players, myTurn } = useGameStore();
  return (
    <div className="relative w-full h-[600px] bg-green-800 rounded-full">
      {/* 公共牌区 */}
      <div className="absolute inset-0 flex items-center justify-center gap-2">
        {community.map((c, i) => <CardView key={i} card={c} />)}
      </div>
      {/* 玩家座位：环形排列 */}
      {players.map((p, i) => (
        <PlayerSeat key={p.id} player={p} position={angleFor(i, players.length)} />
      ))}
      {/* 行动按钮 */}
      {myTurn && <ActionPanel onAct={sendAction} />}
    </div>
  );
}
```

`ActionPanel`：Fold / Call / Raise（Raise 弹出金额输入）。

---

## 5.8 Zustand store

`src/store/game.ts`：
```typescript
interface GameStore {
  roomId: string | null;
  community: string[];
  players: PlayerView[];
  myTurn: boolean;
  pot: number;
  log: string[];
  setRoom: (id: string) => void;
  applyEvent: (e: EventOut) => void;   // WS 事件驱动状态更新
}
```

`applyEvent` 是核心：根据 `e.type` 更新对应字段。WS 订阅调用它。

---

## 5.9 完整流程联调

1. 用户点 "Connect Wallet" → Phantom 连接 devnet。
2. 点 "Create Room"（选 texas_holdem, buy_in 0.01 SOL）→ 后端建桌 + 链上 `create_room`。
3. 第二个浏览器（隐身窗口 + 第二个钱包）"Join Room" → 调 `join_and_stake` 质押。
4. 任一方点 "Start" → WS 推送 `GameStarted` → 牌桌渲染。
5. 轮到行动时 `ActionPanel` 高亮，点击 → POST `/action` → WS 推送 `PlayerAction` + `CommunityCard`。
6. 河牌后 → WS 推送 `GameFinished` → 链上 `settle` → 钱包余额刷新。

---

## 5.10 验证

- 两个浏览器窗口 + 两个 Phantom 账号。
- devnet 跑完一局，UI 显示与链上状态一致（余额变化）。
- 断网/重连：WS 自动重连，状态不丢（store + 重放 `get_room`）。

---

## 验收清单

- [ ] `pnpm dev` 启动，`http://localhost:5173` 打开
- [ ] Phantom 钱包可连接（devnet）
- [ ] Create Room → 两人 Join → Start → 完整一局在 UI 上可见
- [ ] 行动按钮在轮到自己时高亮，提交后对手能看到
- [ ] 结束后赢家钱包余额增加（devnet explorer 可查）
- [ ] 移动端窄屏下牌桌不溢出（Tailwind 响应式）

跑通后进入 [Phase 6](phase-6-production.md)。
