# web3GambleDapp 落地计划索引

起点状态：玩具 demo（后端 Rust 骨架 + 18 行前端 Solana keypair 测试，零链上逻辑）。
目标：最小可运行的 web3 博彩游戏 → 生产可用。

## 环境现状（2026-12-07 实测）

| 工具 | 状态 | 备注 |
|---|---|---|
| Rust / cargo | ❌ 未安装 | Phase 0 安装 rustup |
| Node | v22.19.0 ✅ | |
| npm | 11.5.2 ✅ | 走 npmmirror 镜像 |
| pnpm | 10.9.0 ✅ | 前端优先用 pnpm |
| Solana CLI | ❌ 未安装 | Phase 4 安装 |
| Anchor | ❌ 未安装 | Phase 4 安装 |
| git 仓库 | ❌ 不是 git 仓库 | Phase 6 init |

## 阶段文档

| 文档 | 阶段 | 产出 |
|---|---|---|
| [phase-0-bootstrap.md](phase-0-bootstrap.md) | 环境安装 + 编译修复 | "能 build 能跑" |
| [phase-1-first-game.md](phase-1-first-game.md) | Arc 重构 + 比大小游戏端到端 | "框架跑通一局" |
| [phase-2-texas-holdem.md](phase-2-texas-holdem.md) | 德州扑克规则 | "跑通一局扑克" |
| [phase-3-network-api.md](phase-3-network-api.md) | HTTP/WebSocket API | "能远程开桌对战" |
| [phase-4-onchain-solana.md](phase-4-onchain-solana.md) | Solana 链上质押结算 | "devnet 真金白银" |
| [phase-5-frontend.md](phase-5-frontend.md) | 网页客户端 | "网页上能玩" |
| [phase-6-production.md](phase-6-production.md) | 测试/CI/安全/合规 | "敢上线" |

## 执行原则

1. **Phase 1 是硬检查点**：它验证 `Arc<Mutex>` + 回调 + `Timer` 这套架构能否真正驱动一局游戏。跑不通就先重构，别往下铺。
2. **每个阶段独立可验证**：每篇文档结尾都有「验收命令」，跑通了再进下一阶段。
3. **链上部分默认 devnet**：主网部署涉及法律合规，见 Phase 4 风险提示与 Phase 6 合规章节。
