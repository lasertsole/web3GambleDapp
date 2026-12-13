# 部署 Runbook

> 当前仓库只提供**本地/开发网络**部署路径。主网部署属于阻断项（见 `docs/SECURITY.md`），本文档不提供主网操作步骤。

## 本地开发

```bash
# 后端
cargo run --manifest-path backend/Cargo.toml        # 0.0.0.0:3000
# 前端（另开终端）
cd frontend && npm run dev                              # 127.0.0.1:5173，代理 /rooms → :3000
```

打开 `http://localhost:5173`，创建房间、复制房间 ID、第二个浏览器窗口加入，即可看到 WS 事件驱动的对局过程。

## 容器化（后端）

`backend/Dockerfile`：

```dockerfile
FROM rust:1.82-slim AS builder
WORKDIR /app
COPY backend/ .
RUN cargo build --release

FROM debian:bookworm-slim
COPY --from=builder /app/target/release/gambling /usr/local/bin/gambling
EXPOSE 3000
ENV GAMBLE_ADDR=0.0.0.0:3000
CMD ["gambling"]
```

构建与运行：

```bash
docker build -f backend/Dockerfile -t web3gamble-backend .
docker run -p 3000:3000 -e GAMBLE_ADDR=0.0.0.0:3000 web3gamble-backend
```

## 前端静态产物

```bash
cd frontend && npm run build     # 输出 frontend/dist/
```

可部署到任意静态托管（Vercel / Cloudflare Pages / nginx），需配置环境变量：

- `VITE_PROGRAM_ID`：链上合约地址（devnet）
- `VITE_RPC_URL`：RPC 节点
- 反向代理规则：`/rooms` → 后端 HTTP，`/ws` → 后端 WS（需开启 `Upgrade` 头透传）

## 健康检查

- 后端：任何 `GET /rooms/<任意>` 返回 `200` 或 `404` JSON 即视为存活。
- 前端：`GET /` 返回 `index.html`。

## 生产化缺口（Phase 6 未完成项）

- 多副本下 WS 订阅状态在进程内存（`AppState` 非共享），需引入 Redis pubsub 或 sticky session 才能水平扩展。
- 无 TLS、无限流、无 metrics/告警、无 KYC。
- 合约未部署、未审计。

上述缺口未补齐前，不得对公网开放真实资金入口。
