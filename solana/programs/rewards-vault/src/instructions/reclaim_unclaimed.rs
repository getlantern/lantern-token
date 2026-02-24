use anchor_lang::prelude::*;
use anchor_spl::token_interface::{
    transfer_checked, TransferChecked, TokenInterface,
};
use anchor_spl::token_2022::spl_token_2022::state::Mint as MintState;
use anchor_spl::token_2022::spl_token_2022::extension::StateWithExtensions;

use crate::{EpochDistributor, VaultConfig, VaultError};

#[derive(Accounts)]
pub struct ReclaimUnclaimed<'info> {
    #[account(
        seeds = [b"vault_config"],
        bump = vault_config.bump,
        constraint = vault_config.admin == admin.key() @ VaultError::UnauthorizedAdmin,
    )]
    pub vault_config: Account<'info, VaultConfig>,

    #[account(
        mut,
        seeds = [b"epoch", epoch_distributor.epoch.to_le_bytes().as_ref()],
        bump = epoch_distributor.bump,
        constraint = !epoch_distributor.reclaimed @ VaultError::AlreadyReclaimed,
    )]
    pub epoch_distributor: Account<'info, EpochDistributor>,

    /// CHECK: Token vault ATA, validated by constraint.
    #[account(
        mut,
        constraint = token_vault.key() == vault_config.token_vault,
    )]
    pub token_vault: UncheckedAccount<'info>,

    /// CHECK: Admin's token account, validated by token program during transfer.
    #[account(mut)]
    pub admin_token_account: UncheckedAccount<'info>,

    /// CHECK: Token-2022 mint, validated by constraint.
    #[account(
        constraint = mint.key() == vault_config.mint,
    )]
    pub mint: UncheckedAccount<'info>,

    #[account(mut)]
    pub admin: Signer<'info>,

    pub token_program: Interface<'info, TokenInterface>,
}

pub fn handler(ctx: Context<ReclaimUnclaimed>) -> Result<()> {
    let clock = Clock::get()?;
    let distributor = &ctx.accounts.epoch_distributor;

    require!(
        clock.unix_timestamp > distributor.claim_deadline,
        VaultError::ClaimWindowNotExpired
    );

    let unclaimed = distributor
        .total_reward
        .checked_sub(distributor.total_amount_claimed)
        .ok_or(VaultError::ArithmeticOverflow)?;

    if unclaimed > 0 {
        let bump = ctx.accounts.vault_config.bump;
        let signer_seeds: &[&[&[u8]]] = &[&[b"vault_config", &[bump]]];

        let mint_data = ctx.accounts.mint.try_borrow_data()?;
        let mint_state = StateWithExtensions::<MintState>::unpack(&mint_data)?;
        let decimals = mint_state.base.decimals;
        drop(mint_data);

        transfer_checked(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                TransferChecked {
                    from: ctx.accounts.token_vault.to_account_info(),
                    mint: ctx.accounts.mint.to_account_info(),
                    to: ctx.accounts.admin_token_account.to_account_info(),
                    authority: ctx.accounts.vault_config.to_account_info(),
                },
                signer_seeds,
            ),
            unclaimed,
            decimals,
        )?;
    }

    let distributor = &mut ctx.accounts.epoch_distributor;
    distributor.reclaimed = true;

    msg!(
        "Reclaimed {} unclaimed tokens from epoch {}",
        unclaimed,
        distributor.epoch
    );

    Ok(())
}
