import { useEffect } from 'react';
import { subscribeRoom } from '../api/ws';
import { gameStore } from '../store/game';

/**
 * 订阅指定房间的 WS 事件流，把事件和应用状态喂给全局 store。
 * roomId 变化时自动退订旧房间、订阅新房间；组件卸载时断开连接。
 */
export function useRoom(roomId: string | null) {
  useEffect(() => {
    if (!roomId) {
      gameStore.setConnection('offline');
      return;
    }
    const subscription = subscribeRoom(
      roomId,
      (event) => gameStore.applyEvent(event),
      (status) => gameStore.setConnection(status === 'open' ? 'open' : status === 'closed' ? 'closed' : 'connecting'),
    );
    return () => subscription.close();
  }, [roomId]);
}
