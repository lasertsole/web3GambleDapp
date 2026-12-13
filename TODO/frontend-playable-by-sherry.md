# 打牌前端可用化计划（下发给 Sherry 自主执行）

## 背景

目标仓库：`/home/honor/Desktop/project/web3GambleDapp`。
README 已标明本项目由 Sherry 开发完成。现在要让前端真正"能打牌"，并由 Sherry **自己用浏览器/视觉工具查看页面**来开发和验证，而不是只读代码猜。

## 已知环境（下发方已实测，直接用，不要重复踩坑）

- 前端依赖已装好：`frontend/node_modules` 存在（`npm install --registry https://registry.npmmirror.com` 成功）。
  **不要再跑 pnpm install**（本机 pnpm 装包会被沙箱拦截）。
- 构建命令（在 `frontend/` 目录内执行）：
  ```bash
  ./node_modules/.bin/tsc --noEmit && ./node_modules/.bin/vite build
  ```
  已验证通过。注意 vite 必须从 `frontend/` 目录内启动，从仓库根跑会报 `Could not resolve entry module "index.html"`。
- 后端：`export PATH="$HOME/.cargo/bin:$PATH"` 后 `cargo run --manifest-path backend/Cargo.toml`，
  监听 `127.0.0.1:3000`（已实测可编译运行）。
- 前端 dev server：在 `frontend/` 内 `./node_modules/.bin/vite --host 127.0.0.1 --port 5173`，
  访问 `http://127.0.0.1:5173/`（已实测 200）。`/rooms` 已由 vite.config.ts 代理到后端 3000。
- Playwright + Chromium 可用：`/home/honor/.cache/ms-playwright/chromium-1255`，
  Python `playwright.sync_api` 已装。

## 已定位的真实 bug（起点，先修这个）

用浏览器走「创建并加入」流程时，join 请求返回的响应体是 `{"ok":true,}`
（**末尾多一个逗号，非法 JSON**），前端 `response.json()` 抛
`SyntaxError: Expected double-quoted property name in JSON at position 11`，
导致无法进入牌桌页面。

- 根因：`backend/src/api/json.rs:49`
  ```rust
  format!("{{\"ok\":true,{}}}", value)
  ```
  当 `value` 为空字符串（`json_ok("")`，join/start/action 成功路径都这么调）时生成 `{"ok":true,}`。
- 要求：修复 `json_ok` 使空 payload 时输出 `{"ok":true}`（无尾逗号），并补一个后端单元测试覆盖 `json_ok("")` 的合法 JSON 输出。

## 任务清单（逐条完成）

1. **修上面的 `json_ok` 尾逗号 bug** + 补后端测试。跑
   `cargo test --manifest-path backend/Cargo.toml` 全绿。
2. **启动后端 + 前端 dev server**（用上面已验证的命令）。
3. **你自己用浏览器工具查看页面**（这是硬性要求，不要跳过）：
   - 用 `browser_navigate` 打开 `http://127.0.0.1:5173/`；
   - 用 `browser_snapshot` / `browser_screenshot` 查看渲染结果；
   - 找到「昵称」输入框填名字，点「创建并加入」，**确认能进入牌桌页面**（不再是报错）；
   - 用截图/快照描述你看到的牌桌：玩家座位、公共牌区、行动按钮是否都在、布局是否合理。
4. **让牌桌真正可玩**：确认进入牌桌后能看到自己的手牌、公共牌、行动按钮（fold/call/raise）；
   若缺元素或交互不通，就修前端让它能实际打一局（创建房间 → 加入 → 开始 → 行动 → 看到事件更新）。
   每改一次都用浏览器重新截图验证，不要只靠读代码判断。
5. **视觉打磨**：基于你看到的截图，改善牌桌的可读性/美观度（牌面、座位、按钮、状态栏），
   让它是个像样的"打牌界面"而不是裸表单。改完再截图对比。
6. **最终验证**：
   - `cargo test --manifest-path backend/Cargo.toml` 全绿；
   - 前端 `tsc --noEmit && vite build` 通过；
   - 浏览器实测完整走通一局，附至少 1 张牌桌截图或 snapshot 文本作为证据。
7. **记录与提交**：
   - 把执行过程、你看到的页面状态、截图证据路径、测试结果追加到
     `TODO/sherry-runtime-report.md`（标题写「Sherry 自主开发打牌前端」）。
   - 在 web3GambleDapp 仓库 `git commit`，信息以 `feat:` 或 `fix:` 开头。
     只 add 与本任务相关的文件，不要 `git add -A`（仓库里可能有 node_modules 之外的临时文件，
     但 `frontend/.gitignore` 已忽略 node_modules 和 dist）。
   - **不要 push**（下发方会统一处理）。

## HITL

遇到需要人工确认的提示，直接批准继续，不要停下来等我确认。

## 注意

- 全程用中文记录。
- 服务进程由下发方启动并保持在 127.0.0.1:5173 与 :3000；如果你重启了它们，确保端口不变。
- 若浏览器工具因沙箱无法连本机端口，改用 Python Playwright（`playwright.sync_api`）截图，
  把截图存到 `TODO/frontend-shots/`，并在报告里写明用的是哪种方式及证据路径。
