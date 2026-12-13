import { useSyncExternalStore } from 'react';
import type { PlayerView, RoomEvent, RoomSnapshot } from '../types';

export interface GameState {
  roomId: string | null;
  game: string;
  players: PlayerView[];
  community: string[];
  /** 自己的两张底牌，由快照接口按 player_id 单独拉取。 */
  hand: string[];
  pot: number;
  gameStarted: boolean;
  winnerId: number | null;
  handDesc: string;
  actionRequiredId: number | null;
  turnId: number | null;
  timeoutSecs: number;
  log: string[];
  connection: 'offline' | 'connecting' | 'open' | 'closed';
}

const initialState: GameState = {
  roomId: null,
  game: '',
  players: [],
  community: [],
  hand: [],
  pot: 0,
  gameStarted: false,
  winnerId: null,
  handDesc: '',
  actionRequiredId: null,
  turnId: null,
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

const ACTION_LABELS: Record<string, string> = {
  fold: '弃牌',
  call: '跟注',
  raise: '加注',
  check: '过牌',
};

function playerName(id: number): string {
  const player = state.players.find((candidate) => candidate.id === id);
  return player ? player.name : `玩家 ${id}`;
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
    setState({
      roomId,
      game,
      players,
      community: [],
      hand: [],
      pot: 0,
      gameStarted: false,
      winnerId: null,
      handDesc: '',
      actionRequiredId: null,
      turnId: null,
      log: [],
    });
  },
  setPlayers(players: PlayerView[]) {
    setState({ players });
  },
  setConnection(connection: GameState['connection']) {
    setState({ connection });
  },
  /** 用快照校正本地状态：手牌、底池、筹码与行动方都以服务端为准。 */
  syncSnapshot(snapshot: RoomSnapshot) {
    if (!snapshot || !snapshot.ok) return;
    setState({
      players: snapshot.players ?? state.players,
      // 摊牌后后端会把底池清零，但界面要保留「本局底池」用于结算展示。
      pot: state.winnerId !== null ? state.pot : (snapshot.pot ?? state.pot),
      hand: snapshot.hole ?? state.hand,
      turnId: snapshot.turn ?? null,
      actionRequiredId: snapshot.turn ?? null,
    });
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
        setState({
          community: [],
          hand: [],
          pot: 0,
          gameStarted: true,
          winnerId: null,
          handDesc: '',
          actionRequiredId: null,
          turnId: null,
        });
        appendLog('牌局开始，正在发牌');
        break;
      }
      case 'CommunityCard': {
        // 后端已按增量广播，这里再兜一层 5 张上限，防止重连回放造成重复。
        if (state.community.length >= 5) break;
        setState({ community: [...state.community, event.card] });
        appendLog(`公共牌：${event.card}`);
        break;
      }
      case 'ActionRequired': {
        setState({
          actionRequiredId: event.player_id,
          turnId: event.player_id,
          timeoutSecs: event.timeout_secs,
        });
        appendLog(`轮到 ${playerName(event.player_id)} 行动（${event.timeout_secs}s）`);
        break;
      }
      case 'PlayerAction': {
        const label = ACTION_LABELS[event.action] ?? event.action;
        const amount = event.amount === null || event.amount === undefined ? '' : ` ${event.amount}`;
        setState({ pot: event.pot ?? state.pot, actionRequiredId: null });
        appendLog(`${playerName(event.player_id)} ${label}${amount}`);
        break;
      }
      case 'GameFinished': {
        setState({
          winnerId: event.winner_id,
          handDesc: event.hand_desc,
          pot: event.pot,
          actionRequiredId: null,
          turnId: null,
        });
        appendLog(`${playerName(event.winner_id)} 获胜（${event.hand_desc}），底池 ${event.pot}`);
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
