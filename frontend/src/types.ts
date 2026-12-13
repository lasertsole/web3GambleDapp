// 与后端 API / EventOut 对齐的共享类型定义。

export interface PlayerView {
  id: number;
  name: string;
  token: number;
}

export interface RoomSnapshot {
  ok: boolean;
  room_id: string;
  game: string;
  players: PlayerView[];
}

export type RoomEvent =
  | { type: 'PlayerJoined'; player_id: number; name: string }
  | { type: 'PlayerLeft'; player_id: number }
  | { type: 'GameStarted'; room_id: string }
  | { type: 'CommunityCard'; card: string }
  | { type: 'ActionRequired'; player_id: number; timeout_secs: number }
  | { type: 'PlayerAction'; player_id: number; action: string; amount: number | null }
  | { type: 'GameFinished'; winner_id: number; hand_desc: string; pot: number }
  | { type: 'Error'; code: string; msg: string };
