use anchor_lang::prelude::*;
use anchor_lang::solana_program::system_program;

declare_id!("EscRow11111111111111111111111111111111111111");

pub const MAX_PLAYERS: usize = 10;
pub const MAX_BUY_IN_LAMPORTS: u64 = 10_000_000_000; // 10 SOL，Phase 6 可按合规策略调整

#[program]
pub mod gamble_escrow {
    use super::*;

    pub fn create_room(ctx: Context<CreateRoom>, room_id: [u8; 32], buy_in: u64) -> Result<()> {
        require!(buy_in > 0 && buy_in <= MAX_BUY_IN_LAMPORTS, EscrowError::InvalidBuyIn);

        let room = &mut ctx.accounts.room;
        room.authority = ctx.accounts.authority.key();
        room.room_id = room_id;
        room.buy_in = buy_in;
        room.balance = 0;
        room.settled = false;
        room.players = Vec::with_capacity(MAX_PLAYERS);
        room.bump = ctx.bumps.room;
        Ok(())
    }

    pub fn join_and_stake(ctx: Context<JoinAndStake>, room_id: [u8; 32]) -> Result<()> {
        let room = &mut ctx.accounts.room;
        require_keys_eq!(room.room_id, room_id, EscrowError::RoomIdMismatch);
        require!(!room.settled, EscrowError::AlreadySettled);
        require!(room.players.len() < MAX_PLAYERS, EscrowError::RoomFull);
        require!(
            !room.players.contains(&ctx.accounts.player.key()),
            EscrowError::AlreadyJoined
        );

        let buy_in = room.buy_in;
        require!(ctx.accounts.player.lamports() >= buy_in, EscrowError::InsufficientFunds);

        system_program::transfer(
            CpiContext::new(
                ctx.accounts.system_program.to_account_info(),
                system_program::Transfer {
                    from: ctx.accounts.player.to_account_info(),
                    to: ctx.accounts.room.to_account_info(),
                },
            ),
            buy_in,
        )?;

        room.balance = room.balance.checked_add(buy_in).ok_or(EscrowError::MathOverflow)?;
        room.players.push(ctx.accounts.player.key());
        Ok(())
    }

    /// 后端 authority 按链下牌局结果分配托管余额。
    /// winners[i] 必须按相同顺序出现在 remaining_accounts 中。
    pub fn settle(ctx: Context<Settle>, room_id: [u8; 32], winners: Vec<Pubkey>, amounts: Vec<u64>) -> Result<()> {
        let room = &mut ctx.accounts.room;
        require_keys_eq!(room.room_id, room_id, EscrowError::RoomIdMismatch);
        require!(!room.settled, EscrowError::AlreadySettled);
        require_keys_eq!(room.authority, ctx.accounts.authority.key(), EscrowError::NotAuthority);
        require!(winners.len() == amounts.len(), EscrowError::LengthMismatch);
        require!(winners.len() == ctx.remaining_accounts.len(), EscrowError::LengthMismatch);
        require!(!winners.is_empty(), EscrowError::NoWinners);

        let total = amounts
            .iter()
            .try_fold(0u64, |sum, amount| sum.checked_add(*amount))
            .ok_or(EscrowError::MathOverflow)?;
        require!(total == room.balance, EscrowError::AmountMismatch);

        for (index, (winner, amount)) in winners.iter().zip(amounts.iter()).enumerate() {
            let recipient = &ctx.remaining_accounts[index];
            require_keys_eq!(recipient.key(), *winner, EscrowError::WinnerAccountMismatch);
            require!(*amount > 0, EscrowError::InvalidPayout);

            let room_lamports = &mut room.to_account_info().try_borrow_mut_lamports()?;
            **room_lamports = room_lamports.checked_sub(*amount).ok_or(EscrowError::MathOverflow)?;

            let winner_lamports = &mut recipient.try_borrow_mut_lamports()?;
            **winner_lamports = winner_lamports.checked_add(*amount).ok_or(EscrowError::MathOverflow)?;
        }

        room.balance = 0;
        room.settled = true;
        Ok(())
    }
}

#[derive(Accounts)]
#[instruction(room_id: [u8; 32])]
pub struct CreateRoom<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,
    #[account(
        init,
        payer = authority,
        space = 8 + 32 + 32 + 8 + 8 + 1 + 4 + 32 * MAX_PLAYERS + 1,
        seeds = [b"room", &room_id],
        bump,
    )]
    pub room: Account<'info, Room>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(room_id: [u8; 32])]
pub struct JoinAndStake<'info> {
    #[account(mut)]
    pub player: Signer<'info>,
    #[account(mut, seeds = [b"room", &room_id], bump = room.bump)]
    pub room: Account<'info, Room>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(room_id: [u8; 32])]
pub struct Settle<'info> {
    pub authority: Signer<'info>,
    #[account(mut, seeds = [b"room", &room_id], bump = room.bump)]
    pub room: Account<'info, Room>,
}

#[account]
pub struct Room {
    pub authority: Pubkey,
    pub room_id: [u8; 32],
    pub buy_in: u64,
    pub balance: u64,
    pub settled: bool,
    pub players: Vec<Pubkey>,
    pub bump: u8,
}

#[error_code]
pub enum EscrowError {
    #[msg("Invalid buy-in amount")]
    InvalidBuyIn,
    #[msg("Room id mismatch")]
    RoomIdMismatch,
    #[msg("Room already settled")]
    AlreadySettled,
    #[msg("Room is full")]
    RoomFull,
    #[msg("Player already joined")]
    AlreadyJoined,
    #[msg("Not room authority")]
    NotAuthority,
    #[msg("Length mismatch")]
    LengthMismatch,
    #[msg("No winners supplied")]
    NoWinners,
    #[msg("Amount does not match balance")]
    AmountMismatch,
    #[msg("Insufficient funds")]
    InsufficientFunds,
    #[msg("Math overflow")]
    MathOverflow,
    #[msg("Winner account does not match winners entry")]
    WinnerAccountMismatch,
    #[msg("Invalid payout amount")]
    InvalidPayout,
}
