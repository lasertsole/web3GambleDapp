import type { PlayerView } from '../types';

interface PlayerSeatProps {
  player: PlayerView;
  index: number;
  total: number;
  isMySeat: boolean;
  isActive: boolean;
  isWinner: boolean;
}

/** 按玩家在桌上的序号计算环形坐标，让座位沿椭圆分布。 */
function seatPosition(index: number, total: number): { left: string; top: string } {
  const angle = (index / Math.max(total, 1)) * Math.PI * 2 - Math.PI / 2;
  return {
    left: `${50 + Math.cos(angle) * 40}%`,
    top: `${50 + Math.sin(angle) * 40}%`,
  };
}

export function PlayerSeat({ player, index, total, isMySeat, isActive, isWinner }: PlayerSeatProps) {
  const pos = seatPosition(index, total);
  const classes = ['seat'];
  if (isMySeat) classes.push('seat-me');
  if (isActive) classes.push('seat-active');
  if (isWinner) classes.push('seat-winner');

  return (
    <div className={classes.join(' ')} style={{ left: pos.left, top: pos.top }}>
      <div className="seat-name">{player.name}{isMySeat ? ' (我)' : ''}</div>
      <div className="seat-id">#{player.id}</div>
      <div className="seat-token">筹码 {player.token}</div>
      {isActive && <div className="seat-badge">行动中</div>}
      {isWinner && <div className="seat-badge winner">赢家</div>}
    </div>
  );
}
