# Sherry 本体修复计划：get_browser_manager() 的 NameError

目标仓库：`/home/honor/Desktop/project/sherry_agent`（Sherry 自己的源码，不是 web3GambleDapp）。
当前 dev HEAD：`7530c9bd`（复核时的基线）。

## 1. 问题（稳定可复现）

在 sherry_agent 根目录的干净 venv 里执行：

```bash
.venv/bin/python - <<'PY'
import server.service.browser_manager._singleton as s
print("has _manager:", hasattr(s, "_manager"))   # 实际输出 False
print(s.get_browser_manager())                    # 抛 NameError
PY
```

实际结果：

```
has _manager: False
NameError: name '_manager' is not defined
```

线上表现：会话清理时后端反复打 warning

```
server.service.session.cleanup:purge_session_data:200 -
Failed to close browser pages for <session>: name '_manager' is not defined
```

影响：删除会话时该会话的 Chromium 页面无法立即释放（每页约 100–200 MB），
只能等 1800 秒空闲清扫；因 fail-open 不会中断主流程，属资源泄漏级 bug。

## 2. 根因（已精确定位）

`2026-12-07` 的提交 `14fe595a`（refactor: split the three oversized modules into
stable-facade packages）把单例状态和访问器拆到了两个文件：

- 状态 `_manager` 留在 `server/service/browser_manager/_manager.py:137`
  （`_manager: BrowserManager | None = None`），但该文件里没有任何消费者；
- 访问器 `get_browser_manager()` / `reset_browser_manager()` /
  `shutdown_browser_blocking()` 移到 `server/service/browser_manager/_singleton.py`，
  但只写了 `from ._manager import BrowserManager`（只导入类，未导入 `_manager` 变量），
  也没在本模块初始化 `_manager`，却用 `global _manager` 读写它 → NameError。

`server/service/browser_manager/__init__.py` 只 re-export 了 `BrowserManager` 类和
`get_browser_manager` / `reset_browser_manager` 函数，未 re-export `_manager` 变量，
所以外部调用不受影响。

## 3. 修复要求

1. 在 `server/service/browser_manager/_singleton.py` 模块级初始化单例状态：
   `_manager: BrowserManager | None = None`，放在 import 之后、锁定义附近。
   保持 `get_browser_manager()` 现有的 double-checked locking 逻辑不变。
2. 删除 `server/service/browser_manager/_manager.py` 末尾孤立的 `_manager` 定义及其
   「singleton」分节注释（该文件已不再持有单例状态，留着会造成两处状态分叉）。
   若删除后留下多余空行/注释，一并清理。
3. 确认 `server/service/browser_manager/__init__.py` 的公开导出不受影响
   （`get_browser_manager` / `reset_browser_manager` / `BrowserManager` 仍可用）。

## 4. 测试要求（关键：不要重复现有测试盲区）

现有 `tests/server/test_clear_session_browser_pages.py` 用

```python
monkeypatch.setattr(bm, "get_browser_manager", lambda: manager)
```

把真实访问器整个替换掉了，所以从没走到有缺陷的真实实现，2 个测试全绿仍漏检。

新增一个**不 patch `get_browser_manager` 本身**的回归测试，建议路径
`tests/server/test_browser_manager_singleton.py`，至少覆盖：

1. 直接调用 `s.get_browser_manager()` 不再抛 `NameError`；
   为避免真的拉起 Chromium，可 patch `server.service.browser_manager._singleton.BrowserManager`
   为一个假类（例如 `lambda: object()`），但**必须走真实的 `get_browser_manager` 函数体**。
2. 连续两次调用返回同一个实例（double-checked locking 的单例语义）。
3. `reset_browser_manager()` 后再调用会得到新实例。

运行验证（在 sherry_agent 根目录）：

```bash
.venv/bin/python -m pytest tests/server/test_browser_manager_singleton.py -q
.venv/bin/python -m pytest tests/server/test_clear_session_browser_pages.py -q
```

两个文件都要通过。若全仓 pytest 可快速跑通，也可附加跑一次；若太慢或受环境限制，
至少保证上述两个文件通过，并在报告里写明实际跑了什么。

## 5. 记录与提交

1. 把修复过程、根因、测试结果追加到
   `/home/honor/Desktop/project/web3GambleDapp/TODO/sherry-runtime-report.md`
   （这一节标题写「Sherry 自修复：`_manager` NameError」）。
2. 在 `/home/honor/Desktop/project/sherry_agent` 仓库 `git commit`，
   信息以 `fix:` 开头（例如 `fix(browser): initialize _manager in singleton accessor`）。
   **只 `git add` 与本次修复直接相关的文件**（`_singleton.py`、`_manager.py`、新测试文件）；
   该仓库工作树有大量与本任务无关的临时/未跟踪目录，切勿使用 `git add -A` 或 `git add .`。
3. 不要修改 web3GambleDapp 的业务代码。

## 6. HITL

遇到需要人工确认（HITL）的提示，直接选择批准继续，不要停下来等我确认。
