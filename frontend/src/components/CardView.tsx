interface CardViewProps {
  card?: string | null;
  size?: 'sm' | 'md' | 'lg';
}

const SUITS: Record<string, { symbol: string; red: boolean }> = {
  Hearts: { symbol: '♥', red: true },
  Diamonds: { symbol: '♦', red: true },
  Clubs: { symbol: '♣', red: false },
  Spades: { symbol: '♠', red: false },
};

const RANKS: Record<string, string> = {
  Two: '2',
  Three: '3',
  Four: '4',
  Five: '5',
  Six: '6',
  Seven: '7',
  Eight: '8',
  Nine: '9',
  Ten: '10',
  Jack: 'J',
  Queen: 'Q',
  King: 'K',
  Ace: 'A',
};

/** 后端把牌序列化成 "HeartsAce" / "SpadesTen" 的调试串，这里做可读性映射。 */
export function parseCard(card: string): { rank: string; suit: string; red: boolean; known: boolean } {
  const entry = Object.entries(SUITS).find(([key]) => card.startsWith(key));
  if (!entry) {
    return { rank: card, suit: '', red: false, known: false };
  }
  const [suitKey, suit] = entry;
  const rankKey = card.slice(suitKey.length);
  return { rank: RANKS[rankKey] ?? rankKey, suit: suit.symbol, red: suit.red, known: true };
}

export function CardView({ card, size = 'md' }: CardViewProps) {
  if (!card) {
    return <span className={`card card-empty card-${size}`} aria-label="空牌位" />;
  }
  const parsed = parseCard(card);
  if (!parsed.known) {
    return <span className={`card card-${size}`}>{card}</span>;
  }
  return (
    <span
      className={`card card-${size} ${parsed.red ? 'card-red' : 'card-black'}`}
      aria-label={`${parsed.rank}${parsed.suit}`}
    >
      <span className="card-rank">{parsed.rank}</span>
      <span className="card-suit">{parsed.suit}</span>
    </span>
  );
}
