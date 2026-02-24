use anchor_lang::prelude::*;
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token_interface::TokenInterface;

use crate::VaultConfig;

#[derive(Accounts)]
pub struct InitializeVault<'info> {
    #[account(
        init,
        payer = admin,
        space = 8 + VaultConfig::INIT_SPACE,
        seeds = [b"vault_config"],
        bump,
    )]
    pub vault_config: Account<'info, VaultConfig>,

    /// CHECK: Token-2022 mint, validated by ATA creation.
    pub mint: UncheckedAccount<'info>,

    /// CHECK: ATA for the vault, created via CPI.
    #[account(mut)]
    pub token_vault: UncheckedAccount<'info>,

    #[account(mut)]
    pub admin: Signer<'info>,

    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handler(
    ctx: Context<InitializeVault>,
    base_emission_per_day: u64,
    halving_interval_epochs: u64,
    epoch_duration_seconds: u64,
    claim_window_epochs: u64,
) -> Result<()> {
    // Create the ATA for the vault
    anchor_spl::associated_token::create(CpiContext::new(
        ctx.accounts.associated_token_program.to_account_info(),
        anchor_spl::associated_token::Create {
            payer: ctx.accounts.admin.to_account_info(),
            associated_token: ctx.accounts.token_vault.to_account_info(),
            authority: ctx.accounts.vault_config.to_account_info(),
            mint: ctx.accounts.mint.to_account_info(),
            system_program: ctx.accounts.system_program.to_account_info(),
            token_program: ctx.accounts.token_program.to_account_info(),
        },
    ))?;

    let clock = Clock::get()?;
    let config = &mut ctx.accounts.vault_config;

    config.bump = ctx.bumps.vault_config;
    config.admin = ctx.accounts.admin.key();
    config.mint = ctx.accounts.mint.key();
    config.token_vault = ctx.accounts.token_vault.key();
    config.current_epoch = 0;
    config.total_distributed = 0;
    config.base_emission_per_day = base_emission_per_day;
    config.halving_interval_epochs = halving_interval_epochs;
    config.epoch_duration_seconds = epoch_duration_seconds;
    config.claim_window_epochs = claim_window_epochs;
    config.genesis_timestamp = clock.unix_timestamp;
    config.paused = false;

    msg!("Initialized rewards vault");
    msg!("Token vault ATA: {}", ctx.accounts.token_vault.key());

    Ok(())
}
