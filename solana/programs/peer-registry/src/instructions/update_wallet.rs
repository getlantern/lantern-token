use anchor_lang::prelude::*;

use crate::{PeerError, PeerRecord};

#[derive(Accounts)]
pub struct UpdateWallet<'info> {
    #[account(
        mut,
        seeds = [b"peer", peer_record.peer_pubkey.as_ref()],
        bump = peer_record.bump,
        constraint = peer_record.wallet == current_wallet.key() @ PeerError::UnauthorizedWallet,
    )]
    pub peer_record: Account<'info, PeerRecord>,

    pub current_wallet: Signer<'info>,
}

pub fn handler(ctx: Context<UpdateWallet>, new_wallet: Pubkey) -> Result<()> {
    let record = &mut ctx.accounts.peer_record;
    let old_wallet = record.wallet;
    record.wallet = new_wallet;

    msg!("Updated wallet from {} to {}", old_wallet, new_wallet);

    Ok(())
}
