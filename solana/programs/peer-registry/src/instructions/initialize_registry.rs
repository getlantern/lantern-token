use anchor_lang::prelude::*;

use crate::RegistryConfig;

#[derive(Accounts)]
pub struct InitializeRegistry<'info> {
    #[account(
        init,
        payer = admin,
        space = 8 + RegistryConfig::INIT_SPACE,
        seeds = [b"registry_config"],
        bump,
    )]
    pub registry_config: Account<'info, RegistryConfig>,

    #[account(mut)]
    pub admin: Signer<'info>,

    pub system_program: Program<'info, System>,
}

pub fn handler(ctx: Context<InitializeRegistry>) -> Result<()> {
    let config = &mut ctx.accounts.registry_config;
    config.bump = ctx.bumps.registry_config;
    config.admin = ctx.accounts.admin.key();

    msg!("Initialized peer registry config");

    Ok(())
}
