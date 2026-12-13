#!/usr/bin/env python3
"""通过 WS 把 phase-6-test-hardening.md 下发给独立 Sherry Agent，全程落盘。

用法：
    .venv/bin/python TODO/sherry_dispatch.py

前置：Sherry 后端已在 127.0.0.1:8080 运行（普通终端 ./start.sh 启动）。
流程：GET /auth/ws-ticket → WS /sessions/agent/ws → 发任务帧 →
      自动回 hitl_response → 收到 done 后退出。所有 WS 帧写入日志。
"""
import json
import sys
import time
import uuid
import urllib.request
from pathlib import Path

try:
    import websocket  # websocket-client
except ImportError:
    sys.exit("需要 websocket-client: .venv/bin/pip install websocket-client")

BASE = "http://127.0.0.1:8080"
WS_BASE = "ws://127.0.0.1:8080"
SESSION_ID = "w3g-phase6-" + uuid.uuid4().hex[:8]
PLAN = Path(__file__).with_name("phase-6-test-hardening.md")
LOG = Path(__file__).with_name("sherry-dispatch-log.jsonl")
TIMEOUT = 900  # 15 分钟

# 绕过本机代理，直连回环
opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def get_gateway_token() -> str:
    """agent/ws 握手必须携带 gateway token（auth.check_ws 强制校验）。"""
    with opener.open(f"{BASE}/auth/token", timeout=5) as resp:
        data = json.loads(resp.read())
    token = resp.headers.get("token") or data.get("token")
    if not token:
        raise RuntimeError(f"领 gateway token 失败: {data}")
    return token


def mint_ticket() -> str:
    with opener.open(f"{BASE}/auth/ws-ticket", timeout=5) as resp:
        data = json.loads(resp.read())
    if not data.get("success"):
        raise RuntimeError(f"领 ticket 失败: {data}")
    return data["ticket"]


def log(frame: dict) -> None:
    with LOG.open("a", encoding="utf-8") as f:
        f.write(json.dumps({"ts": time.time(), **frame}, ensure_ascii=False) + "\n")


def main() -> int:
    task_text = (
        "请执行计划文件 /home/honor/Desktop/project/web3GambleDapp/TODO/phase-6-test-hardening.md 中的全部任务。\n"
        "要求：\n"
        "1. 逐条完成三个任务，新增/修改测试文件；\n"
        "2. 只用现有 cargo 工具链，不要安装任何第三方依赖；\n"
        "3. 跑 cargo test --manifest-path backend/Cargo.toml 验证全绿；\n"
        "4. 把执行结果与 cargo test 输出摘要追加到 TODO/sherry-runtime-report.md；\n"
        "5. git commit（信息以 test: 开头）。\n"
        "如遇到需要人工确认（HITL）的提示，直接选择批准继续，不要停下来等我确认。"
    )
    if not PLAN.exists():
        sys.exit(f"计划文件不存在: {PLAN}")

    ticket = mint_ticket()
    token = get_gateway_token()
    url = (
        f"{WS_BASE}/sessions/agent/ws?session_id={SESSION_ID}"
        f"&ticket={ticket}&token={token}"
    )
    log({"event": "connect", "url": url.replace(token, "<token>")})
    ws = websocket.create_connection(url, timeout=TIMEOUT)
    msg_id = uuid.uuid4().hex
    payload = {
        "session_id": SESSION_ID,
        "msg_id": msg_id,
        "origin": "user",
        "multi_modal_message": {
            "text": task_text,
            "image_base64_list": [], "image_path_list": [],
            "audio_bytes_list": [], "audio_path_list": [],
            "video_bytes_list": [], "video_path_list": [],
        },
    }
    ws.send(json.dumps(payload, ensure_ascii=False))
    log({"event": "send_task", "msg_id": msg_id, "text": task_text})
    print(f"[dispatch] 任务已下发 msg_id={msg_id}，等待 Sherry 执行…")

    deadline = time.time() + TIMEOUT
    hits = 0
    while time.time() < deadline:
        try:
            raw = ws.recv()
        except websocket.WebSocketTimeoutException:
            log({"event": "timeout"})
            print("[dispatch] 超时")
            return 2
        except Exception as exc:
            log({"event": "recv_error", "error": str(exc)})
            print(f"[dispatch] 接收异常: {exc}")
            return 2
        if not raw:
            continue
        try:
            frame = json.loads(raw)
        except Exception:
            log({"event": "raw", "data": raw[:500]})
            continue
        log({"event": "frame", "frame": frame})
        # 服务端帧用 "event" 字段；事件类型形如 hitl_request / turn_started / done
        ftype = frame.get("event", "") or frame.get("type", "")
        # 自动批准 HITL：服务端 _handle_hitl_response 要求 {"type":"hitl_response","decision":"approve"}
        if "hitl" in str(ftype).lower():
            hits += 1
            reply = {
                "type": "hitl_response",
                "session_id": SESSION_ID,
                "decision": "approve",
                "message": "auto-approved by dispatch script",
            }
            ws.send(json.dumps(reply, ensure_ascii=False))
            log({"event": "hitl_approve", "reply": reply})
            print(f"[dispatch] 已自动批准 HITL #{hits}", flush=True)
        if ftype in ("done", "stopped", "error"):
            log({"event": "terminal", "type": ftype, "frame": frame})
            print(f"[dispatch] 结束 type={ftype}")
            ws.close()
            return 0 if ftype != "error" else 1
    ws.close()
    return 2


if __name__ == "__main__":
    sys.exit(main())
