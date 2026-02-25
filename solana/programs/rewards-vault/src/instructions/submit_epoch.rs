use anchor_lang::prelude::*;
use anchor_spl::token_interface::{
    mint_to, MintTo, TokenInterface,
};

use crate::{EpochDistributor, VaultConfig, VaultError};

#[derive(Accounts)]
#[instruction(epoch: u64)]
pub struct SubmitEpoch<'info> {
    #[account(
        mut,
        seeds = [b"vault_config"],
        bump = vault_config.bump,
        constraint = vault_config.admin == admin.key() @ VaultError::UnauthorizedAdmin,
        constraint = !vault_config.paused @ VaultError::VaultPaused,
    )]
    pub vault_config: Account<'info, VaultConfig>,

    #[account(
        init,
        payer = admin,
        space = 8 + EpochDistributor::INIT_SPACE,
        seeds = [b"epoch", epoch.to_le_bytes().as_ref()],
        bump,
    )]
    pub epoch_distributor: Account<'info, EpochDistributor>,

    /// CHECK: Token-2022 mint, validated by constraint.
    #[account(
        mut,
        constraint = mint.key() == vault_config.mint,
    )]
    pub mint: UncheckedAccount<'info>,

    /// CHECK: Token vault ATA, validated by constraint.
    #[account(
        mut,
        constraint = token_vault.key() == vault_config.token_vault,
    )]
    pub token_vault: UncheckedAccount<'info>,

    #[account(mut)]
    pub admin: Signer<'info>,

    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handler(
    ctx: Context<SubmitEpoch>,
    epoch: u64,
    root: [u8; 32],
    total_reward: u64,
    max_num_nodes: u64,
) -> Result<()> {
    let config = &ctx.accounts.vault_config;

    require!(epoch == config.current_epoch, VaultError::InvalidEpoch);

    let halving_count = if config.halving_interval_epochs > 0 {
        epoch / config.halving_interval_epochs
    } else {
        0
    };
    let effective_halvings = halving_count.min(63);

    let epoch_days_numerator = config.epoch_duration_seconds;
    let seconds_per_day: u64 = 86_400;

    let halved_daily = config
        .base_emission_per_day
        .checked_shr(effective_halvings as u32)
        .unwrap_or(0);
    let max_epoch_emission = halved_daily
        .checked_mul(epoch_days_numerator)
        .ok_or(VaultError::ArithmeticOverflow)?
        .checked_div(seconds_per_day)
        .ok_or(VaultError::ArithmeticOverflow)?;

    require!(total_reward <= max_epoch_emission, VaultError::EmissionCapExceeded);

    let bump = config.bump;
    let signer_seeds: &[&[&[u8]]] = &[&[b"vault_config", &[bump]]];

    mint_to(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            MintTo {
                mint: ctx.accounts.mint.to_account_info(),
                to: ctx.accounts.token_vault.to_account_info(),
                authority: ctx.accounts.vault_config.to_account_info(),
            },
            signer_seeds,
        ),
        total_reward,
    )?;

    let clock = Clock::get()?;

    let claim_window_epochs_i64 = i64::try_from(config.claim_window_epochs)
        .map_err(|_| error!(VaultError::ArithmeticOverflow))?;
    let epoch_duration_i64 = i64::try_from(config.epoch_duration_seconds)
        .map_err(|_| error!(VaultError::ArithmeticOverflow))?;
    let claim_deadline_delta = claim_window_epochs_i64
        .checked_mul(epoch_duration_i64)
        .ok_or(error!(VaultError::ArithmeticOverflow))?;
    let claim_deadline = clock
        .unix_timestamp
        .checked_add(claim_deadline_delta)
        .ok_or(error!(VaultError::ArithmeticOverflow))?;

    let distributor = &mut ctx.accounts.epoch_distributor;
    distributor.bump = ctx.bumps.epoch_distributor;
    distributor.epoch = epoch;
    distributor.root = root;
    distributor.mint = ctx.accounts.mint.key();
    distributor.total_reward = total_reward;
    distributor.max_num_nodes = max_num_nodes;
    distributor.total_amount_claimed = 0;
    distributor.num_nodes_claimed = 0;
    distributor.submitted_at = clock.unix_timestamp;
    distributor.claim_deadline = claim_deadline;
    distributor.admin = ctx.accounts.admin.key();
    distributor.reclaimed = false;

    let config = &mut ctx.accounts.vault_config;
    config.current_epoch = epoch + 1;
    config.total_distributed = config
        .total_distributed
        .checked_add(total_reward as u128)
        .ok_or(VaultError::ArithmeticOverflow)?;

    msg!("Submitted epoch {} with {} total reward", epoch, total_reward);

    Ok(())
}
