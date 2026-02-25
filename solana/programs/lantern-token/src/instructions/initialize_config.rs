use anchor_lang::prelude::*;

use crate::{TokenConfig, DECIMALS, TOTAL_SUPPLY};

#[derive(Accounts)]
pub struct InitializeConfig<'info> {
    #[account(
        init,
        payer = admin,
        space = 8 + TokenConfig::INIT_SPACE,
        seeds = [b"token_config"],
        bump,
    )]
    pub token_config: Account<'info, TokenConfig>,

    /// CHECK: Validated as the PDA-derived mint.
    #[account(
        seeds = [b"lantern_mint"],
        bump,
    )]
    pub mint: UncheckedAccount<'info>,

    #[account(mut)]
    pub admin: Signer<'info>,

    pub system_program: Program<'info, System>,
}

pub fn handler(ctx: Context<InitializeConfig>, rewards_vault_program: Pubkey) -> Result<()> {
    let config = &mut ctx.accounts.token_config;
    config.bump = ctx.bumps.token_config;
    config.admin = ctx.accounts.admin.key();
    config.mint = ctx.accounts.mint.key();
    config.rewards_vault_program = rewards_vault_program;
    config.total_supply = TOTAL_SUPPLY;
    config.decimals = DECIMALS;

    msg!("Initialized token config");

    Ok(())
}
