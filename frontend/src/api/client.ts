import type { RoomSnapshot } from '../types';

const BASE = '/rooms';

export interface CreateRoomResponse {
  ok: boolean;
  room_id?: string;
  error?: { code: string; msg: string };
}

async function post(path: string, body: unknown): Promise<any> {
  const response = await fetch(path, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  });
  return response.json();
}

export function createRoom(game: string, buyIn: number) {
  return post(BASE, { game, buy_in: buyIn }) as Promise<CreateRoomResponse>;
}

export function joinRoom(roomId: string, playerId: number, name: string) {
  return post(`${BASE}/${roomId}/join`, { player_id: playerId, name });
}

export function startGame(roomId: string) {
  return post(`${BASE}/${roomId}/start`, {});
}

export function playerAction(roomId: string, playerId: number, action: string, amount?: number) {
  return post(`${BASE}/${roomId}/action`, { player_id: playerId, action, amount });
}

/**
 * 拉取房间快照。带上 playerId 时，后端只返回该玩家自己的两张底牌
 * （`?player_id=` 由后端按 viewer 过滤，不会泄露对手手牌）。
 */
export function getRoom(roomId: string, playerId?: number): Promise<RoomSnapshot> {
  const suffix = playerId === undefined ? '' : `?player_id=${playerId}`;
  return fetch(`${BASE}/${roomId}${suffix}`).then(response => response.json());
}
