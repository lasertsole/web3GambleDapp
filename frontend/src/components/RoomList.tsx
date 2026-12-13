import { useState, type ChangeEvent } from 'react';
import { createRoom, joinRoom, getRoom } from '../api/client';
import type { RoomSnapshot } from '../types';

interface RoomListProps {
  playerId: number;
  playerName: string;
  onPlayerNameChange: (name: string) => void;
  onEnter: (roomId: string) => void;
}

export function RoomList({ playerId, playerName, onPlayerNameChange, onEnter }: RoomListProps) {
  const [game, setGame] = useState('texas_holdem');
  const [buyIn, setBuyIn] = useState(10);
  const [joinId, setJoinId] = useState('');
  const [error, setError] = useState('');

  const handleCreate = async () => {
    setError('');
    try {
      const result = await createRoom(game, buyIn);
      if (!result.ok || !result.room_id) {
        setError(result.error?.msg ?? '创建房间失败');
        return;
      }
      await doJoin(result.room_id);
      onEnter(result.room_id);
    } catch (e) {
      setError(String(e));
    }
  };

  const doJoin = async (roomId: string) => {
    const result = await joinRoom(roomId, playerId, playerName || `Player${playerId}`);
    if (!result.ok) throw new Error(result.error?.msg ?? '加入房间失败');
  };

  const handleJoin = async () => {
    setError('');
    const id = joinId.trim();
    if (!id) {
      setError('请输入房间 ID');
      return;
    }
    try {
      const snapshot: RoomSnapshot = await getRoom(id);
      if (!snapshot.ok) throw new Error('房间不存在');
      await doJoin(id);
      onEnter(id);
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <section className="room-list">
      <h1>Game Table · devnet 演示</h1>
      <p className="muted">本地/开发网络原型，仅用于工程验证，不接收真实资金。</p>

      <div className="form-row">
        <label>昵称</label>
        <input value={playerName} onChange={(e: ChangeEvent<HTMLInputElement>) => onPlayerNameChange(e.target.value)} placeholder={`Player${playerId}`} />
      </div>

      <div className="panel">
        <h2>创建房间</h2>
        <div className="form-row">
          <label>游戏</label>
          <select value={game} onChange={(e: ChangeEvent<HTMLSelectElement>) => setGame(e.target.value)}>
            <option value="texas_holdem">德州扑克</option>
            <option value="compare_high">比大小</option>
          </select>
        </div>
        <div className="form-row">
          <label>买入</label>
          <input type="number" min={1} value={buyIn} onChange={(e: ChangeEvent<HTMLInputElement>) => setBuyIn(Number(e.target.value))} />
        </div>
        <button onClick={handleCreate}>创建并加入</button>
      </div>

      <div className="panel">
        <h2>加入房间</h2>
        <div className="form-row">
          <label>房间 ID</label>
          <input value={joinId} onChange={(e: ChangeEvent<HTMLInputElement>) => setJoinId(e.target.value)} placeholder="r-..." />
        </div>
        <button onClick={handleJoin}>加入</button>
      </div>

      {error && <div className="error-box">{error}</div>}
    </section>
  );
}
