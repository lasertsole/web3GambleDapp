import type { PlayerView } from '../types';

interface PlayerSeatProps {
  player: PlayerView;
  /** 自己在桌上固定坐底部，其他玩家沿上半圈排布。 */
  slot: number;
  slots: number;
  isMySeat: boolean;
  isActive: boolean;
  isWinner: boolean;
}

function opponentPosition(slot: number, slots: number): { left: string; top: string } {
  if (slots <= 1) return { left: '50%', top: '8%' };
  const t = slot / (slots - 1);
  const theta = Math.PI * (0.14 + 0.72 * t);
  return {
    left: `${50 + Math.cos(theta) * 46}%`,
    top: `${50 - Math.sin(theta) * 44}%`,
  };
}

export function PlayerSeat({ player, slot, slots, isMySeat, isActive, isWinner }: PlayerSeatProps) {
  const pos = isMySeat ? { left: '50%', top: '90%' } : opponentPosition(slot, slots);
  const classes = ['seat'];
  if (isMySeat) classes.push('seat-me');
  if (isActive) classes.push('seat-active');
  if (isWinner) classes.push('seat-winner');

  return (
    <div className={classes.join(' ')} style={pos}>
      <div className="seat-avatar" aria-hidden="true">{player.name.slice(0, 1).toUpperCase()}</div>
      <div className="seat-body">
        <div className="seat-name">
          {player.name}
          {isMySeat && <span className="seat-you">我</span>}
        </div>
        <div className="seat-token">筹码 {player.token}</div>
      </div>
      {isActive && <div className="seat-badge">行动中</div>}
      {isWinner && <div className="seat-badge winner">赢家</div>}
    </div>
  );
}
