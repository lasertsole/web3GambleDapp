# Phase 6 追加计划 — 后端测试补强（下发给 Sherry 执行）

> 目标：补齐 `TODO/phase-6-production.md` §6.1 列出的、目前尚未覆盖的关键测试场景。
> 环境约束：**不要安装任何新的第三方依赖**（本机 `cargo`/`pnpm` 装包会被沙箱拦截）。只用
> `backend/Cargo.toml` 现有依赖（当前为零外部依赖）与 `cargo test` 验证。
> 完成标准：`cargo test --manifest-path backend/Cargo.toml` 全绿，且新增测试确实覆盖下列场景。

---

## 任务 1：平局 split pot

文件：`backend/tests/texas_holdem.rs`

构造两名玩家底牌 + 公共牌完全对称、牌型完全相同的局面（例如双方都是同一点数对的葫芦，或
共用公共牌形成同等牌型），设置奖池为 40，调用 `game_finish()`，断言：

- 两名玩家筹码增量相等；
- 两人增量之和 == 奖池总额（40），奖池被清空。

提示：可参照现有 `full_game_sweeps_pot_to_best_hand` 的写法；`evaluate_7` 的 `HandEvaluation`
已实现 `PartialEq`，`game_finish` 会把并列最优者都列入 winners。

## 任务 2：非法状态迁移应触发断言

文件：`backend/tests/game_state.rs`（新建）

`Game::translate_game_state` 用 `assert_eq!` 守卫状态机。用 `#[should_panic]` 验证：

- 未开局（`NotStarted`）时调用 `game_pause()` 应当 panic；
- `Finished` 状态下调用 `game_progress()` 应当 panic。

同时验证合法迁移路径：`NotStarted -> InProgress -> Paused -> InProgress -> Finished` 不 panic，
并可用 `game.game_state()` 读取到正确的 `GameState`。

注意：构造 `Game` 需要一个 `GameRule`，可直接复用
`gambling::game::game_projects::compare_high::build_compare_high_rule()`。

## 任务 3：满桌拒绝加入（若引擎支持）

文件：`backend/tests/game_state.rs`

检查 `AppState::create_room` / `join_room` 是否有玩家数上限（Phase 6 目标是单房 ≤ 10 人）。
若已有上限，补测试验证第 11 名玩家被拒绝；**若当前引擎根本没有人数上限，不要自行新增业务
限制**，只需在 `TODO/sherry-runtime-report.md` 里记一条「引擎缺少单房人数上限」的发现即可，
本任务视为完成。

---

## 交付

1. 提交新增/修改的测试文件（git commit，信息以 `test:` 开头）。
2. 在 `TODO/sherry-runtime-report.md` 追加一节「Phase 6 测试补强执行记录」，写明：
   - 每个任务是否完成、对应测试函数名；
   - `cargo test` 最终输出摘要（通过数 / 失败数）；
   - 执行过程中 Sherry 本体有无报错、卡死、异常重试；如有，列出证据（命令 + 输出片段）。

## 验收

- `cargo test --manifest-path backend/Cargo.toml` 全绿；
- 报告文件已追加；
- 变更已 commit。
