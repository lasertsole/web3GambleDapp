import { useSyncExternalStore } from 'react';
import type { PlayerView, RoomEvent } from '../types';

export interface GameState {
  roomId: string | null;
  game: string;
  players: PlayerView[];
  community: string[];
  pot: number;
  winnerId: number | null;
  handDesc: string;
  actionRequiredId: number | null;
  timeoutSecs: number;
  log: string[];
  connection: 'offline' | 'connecting' | 'open' | 'closed';
}

const initialState: GameState = {
  roomId: null,
  game: '',
  players: [],
  community: [],
  pot: 0,
  winnerId: null,
  handDesc: '',
  actionRequiredId: null,
  timeoutSecs: 0,
  log: [],
  connection: 'offline',
};

let state: GameState = initialState;
const listeners = new Set<() => void>();

function setState(patch: Partial<GameState>) {
  state = { ...state, ...patch };
  listeners.forEach((listener) => listener());
}

function appendLog(line: string) {
  // 只保留最近 100 条，避免长局无限增长
  setState({ log: [...state.log.slice(-99), line] });
}

const store = {
  subscribe(listener: () => void) {
    listeners.add(listener);
    return () => listeners.delete(listener);
  },
  getSnapshot() {
    return state;
  },
  reset() {
    state = { ...initialState };
    listeners.forEach((listener) => listener());
  },
  setRoom(roomId: string, game: string, players: PlayerView[] = []) {
    setState({ roomId, game, players, community: [], pot: 0, winnerId: null, handDesc: '', log: [] });
  },
  setPlayers(players: PlayerView[]) {
    setState({ players });
  },
  setConnection(connection: GameState['connection']) {
    setState({ connection });
  },
  /** WS 事件驱动的状态更新，是前端状态机的核心入口。 */
  applyEvent(event: RoomEvent) {
    switch (event.type) {
      case 'PlayerJoined': {
        if (state.players.some((p) => p.id === event.player_id)) break;
        setState({ players: [...state.players, { id: event.player_id, name: event.name, token: 0 }] });
        appendLog(`${event.name} 加入房间`);
        break;
      }
      case 'PlayerLeft': {
        setState({ players: state.players.filter((p) => p.id !== event.player_id) });
        appendLog(`玩家 ${event.player_id} 离开房间`);
        break;
      }
      case 'GameStarted': {
        setState({ community: [], pot: 0, winnerId: null, handDesc: '', actionRequiredId: null });
        appendLog('牌局开始');
        break;
      }
      case 'CommunityCard': {
        setState({ community: [...state.community, event.card] });
        appendLog(`公共牌：${event.card}`);
        break;
      }
      case 'ActionRequired': {
        setState({ actionRequiredId: event.player_id, timeoutSecs: event.timeout_secs });
        appendLog(`等待玩家 ${event.player_id} 行动（${event.timeout_secs}s）`);
        break;
      }
      case 'PlayerAction': {
        const amount = event.amount === null ? '' : ` ${event.amount}`;
        appendLog(`玩家 ${event.player_id} ${event.action}${amount}`);
        break;
      }
      case 'GameFinished': {
        setState({ winnerId: event.winner_id, handDesc: event.hand_desc, pot: event.pot, actionRequiredId: null });
        appendLog(`玩家 ${event.winner_id} 获胜（${event.hand_desc}），奖池 ${event.pot}`);
        break;
      }
      case 'Error': {
        appendLog(`错误 [${event.code}]：${event.msg}`);
        break;
      }
    }
  },
};

export function useGameStore(): GameState {
  return useSyncExternalStore(store.subscribe, store.getSnapshot, store.getSnapshot);
}

export const gameStore = store;
