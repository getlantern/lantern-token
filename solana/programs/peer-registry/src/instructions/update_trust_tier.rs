use anchor_lang::prelude::*;

use crate::{PeerError, PeerRecord};

#[derive(Accounts)]
pub struct UpdateTrustTier<'info> {
    #[account(
        mut,
        seeds = [b"peer", peer_record.peer_pubkey.as_ref()],
        bump = peer_record.bump,
        constraint = peer_record.admin == admin.key() @ PeerError::UnauthorizedAdmin,
    )]
    pub peer_record: Account<'info, PeerRecord>,

    pub admin: Signer<'info>,
}

pub fn handler(ctx: Context<UpdateTrustTier>, new_tier: u8) -> Result<()> {
    require!(new_tier <= 4, PeerError::InvalidTrustTier);

    let record = &mut ctx.accounts.peer_record;
    let old_tier = record.trust_tier;
    record.trust_tier = new_tier;

    msg!("Updated trust tier from {} to {}", old_tier, new_tier);

    Ok(())
}
