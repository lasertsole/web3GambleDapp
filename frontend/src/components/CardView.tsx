interface CardViewProps {
  card: string;
}

/** 后端把牌序列化成形如 "HeartsAce" / "SpadesTen" 的调试串，这里做可读性映射。 */
function prettyCard(card: string): string {
  const suitMap: Record<string, string> = {
    Hearts: '♥',
    Diamonds: '♦',
    Clubs: '♣',
    Spades: '♠',
  };
  const rankMap: Record<string, string> = {
    Two: '2', Three: '3', Four: '4', Five: '5', Six: '6', Seven: '7',
    Eight: '8', Nine: '9', Ten: '10', Jack: 'J', Queen: 'Q', King: 'K', Ace: 'A',
  };
  const suitEntry = Object.entries(suitMap).find(([key]) => card.startsWith(key));
  if (!suitEntry) return card;
  const rank = card.slice(suitEntry[0].length);
  return `${suitEntry[1]}${rankMap[rank] ?? rank}`;
}

export function CardView({ card }: CardViewProps) {
  return <span className="card">{prettyCard(card)}</span>;
}
