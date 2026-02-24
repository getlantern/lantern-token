use anchor_lang::prelude::*;

use crate::PeerRecord;

#[derive(Accounts)]
#[instruction(peer_pubkey: [u8; 32])]
pub struct RegisterPeer<'info> {
    #[account(
        init,
        payer = admin,
        space = 8 + PeerRecord::INIT_SPACE,
        seeds = [b"peer", peer_pubkey.as_ref()],
        bump,
    )]
    pub peer_record: Account<'info, PeerRecord>,

    #[account(mut)]
    pub admin: Signer<'info>,

    pub system_program: Program<'info, System>,
}

pub fn handler(ctx: Context<RegisterPeer>, peer_pubkey: [u8; 32], wallet: Pubkey) -> Result<()> {
    let record = &mut ctx.accounts.peer_record;
    let clock = Clock::get()?;

    record.bump = ctx.bumps.peer_record;
    record.peer_pubkey = peer_pubkey;
    record.wallet = wallet;
    record.registered_at = clock.unix_timestamp;
    record.cumulative_bandwidth = 0;
    record.trust_tier = 0;
    record.is_active = true;
    record.admin = ctx.accounts.admin.key();

    msg!("Registered peer with wallet {}", wallet);

    Ok(())
}
