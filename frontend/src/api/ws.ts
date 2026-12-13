import type { RoomEvent } from '../types';

export type { RoomEvent };

export interface Subscription {
  close: () => void;
}

export type ConnectionStatus = 'connecting' | 'open' | 'closed';

/**
 * 订阅房间的 WebSocket 事件流（后端 GET /rooms/:id/stream）。
 * 使用相对路径，Vite dev server 会把 /rooms 与 /ws 代理到 127.0.0.1:3000。
 * 断线后自动重连；后端会在连接建立时回放历史事件，因此重连不会丢状态。
 */
export function subscribeRoom(
  roomId: string,
  onEvent: (event: RoomEvent) => void,
  onStatus?: (status: ConnectionStatus) => void,
): Subscription {
  let closed = false;
  let socket: WebSocket | null = null;
  let retry: ReturnType<typeof setTimeout> | null = null;
  const scheme = location.protocol === 'https:' ? 'wss' : 'ws';
  const url = `${scheme}://${location.host}/rooms/${encodeURIComponent(roomId)}/stream`;

  const connect = () => {
    if (closed) return;
    onStatus?.('connecting');
    const ws = new WebSocket(url);
    socket = ws;
    ws.onopen = () => onStatus?.('open');
    ws.onmessage = (msg) => {
      try {
        const event = JSON.parse(String(msg.data)) as RoomEvent;
        if (event && typeof event.type === 'string') onEvent(event);
      } catch {
        // 忽略格式不正确的帧，避免一条坏消息中断整条流
      }
    };
    ws.onerror = () => ws.close();
    ws.onclose = () => {
      onStatus?.('closed');
      if (!closed) retry = setTimeout(connect, 1000);
    };
  };

  connect();

  return {
    close() {
      closed = true;
      if (retry) clearTimeout(retry);
      socket?.close();
    },
  };
}
