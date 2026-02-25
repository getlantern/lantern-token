use anchor_lang::prelude::*;
use anchor_spl::token_interface::{
    transfer_checked, TransferChecked, TokenInterface,
};
use anchor_spl::token_2022::spl_token_2022::state::Mint as MintState;
use anchor_spl::token_2022::spl_token_2022::extension::StateWithExtensions;

use crate::merkle_verify::{compute_leaf, verify_proof};
use crate::{ClaimStatus, EpochDistributor, VaultConfig, VaultError};

#[derive(Accounts)]
pub struct ClaimRewards<'info> {
    #[account(
        seeds = [b"vault_config"],
        bump = vault_config.bump,
    )]
    pub vault_config: Account<'info, VaultConfig>,

    #[account(
        mut,
        seeds = [b"epoch", epoch_distributor.epoch.to_le_bytes().as_ref()],
        bump = epoch_distributor.bump,
    )]
    pub epoch_distributor: Account<'info, EpochDistributor>,

    #[account(
        init,
        payer = claimant,
        space = 8 + ClaimStatus::INIT_SPACE,
        seeds = [b"claim", claimant.key().as_ref(), epoch_distributor.key().as_ref()],
        bump,
    )]
    pub claim_status: Account<'info, ClaimStatus>,

    /// CHECK: Token vault ATA, validated by constraint.
    #[account(
        mut,
        constraint = token_vault.key() == vault_config.token_vault,
    )]
    pub token_vault: UncheckedAccount<'info>,

    /// CHECK: Claimant's token account, validated by token program during transfer.
    #[account(mut)]
    pub claimant_token_account: UncheckedAccount<'info>,

    /// CHECK: Token-2022 mint, validated by constraint.
    #[account(
        constraint = mint.key() == vault_config.mint,
    )]
    pub mint: UncheckedAccount<'info>,

    #[account(mut)]
    pub claimant: Signer<'info>,

    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handler(ctx: Context<ClaimRewards>, amount: u64, proof: Vec<[u8; 32]>) -> Result<()> {
    let clock = Clock::get()?;
    let distributor = &ctx.accounts.epoch_distributor;

    require!(
        clock.unix_timestamp <= distributor.claim_deadline,
        VaultError::ClaimWindowExpired
    );

    let claimant_key = ctx.accounts.claimant.key().to_bytes();
    let leaf = compute_leaf(&claimant_key, amount);
    require!(
        verify_proof(&proof, distributor.root, leaf),
        VaultError::InvalidMerkleProof
    );

    // Read decimals from the mint account
    let mint_data = ctx.accounts.mint.try_borrow_data()?;
    let mint_state = StateWithExtensions::<MintState>::unpack(&mint_data)?;
    let decimals = mint_state.base.decimals;
    drop(mint_data);

    let bump = ctx.accounts.vault_config.bump;
    let signer_seeds: &[&[&[u8]]] = &[&[b"vault_config", &[bump]]];

    transfer_checked(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            TransferChecked {
                from: ctx.accounts.token_vault.to_account_info(),
                mint: ctx.accounts.mint.to_account_info(),
                to: ctx.accounts.claimant_token_account.to_account_info(),
                authority: ctx.accounts.vault_config.to_account_info(),
            },
            signer_seeds,
        ),
        amount,
        decimals,
    )?;

    let claim = &mut ctx.accounts.claim_status;
    claim.bump = ctx.bumps.claim_status;
    claim.claimant = ctx.accounts.claimant.key();
    claim.amount = amount;
    claim.claimed_at = clock.unix_timestamp;
    claim.epoch = distributor.epoch;

    let distributor = &mut ctx.accounts.epoch_distributor;
    distributor.total_amount_claimed = distributor
        .total_amount_claimed
        .checked_add(amount)
        .ok_or(VaultError::ArithmeticOverflow)?;
    distributor.num_nodes_claimed = distributor
        .num_nodes_claimed
        .checked_add(1)
        .ok_or(VaultError::ArithmeticOverflow)?;

    msg!(
        "Claimed {} tokens for epoch {}",
        amount,
        distributor.epoch
    );

    Ok(())
}
