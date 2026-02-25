use anchor_lang::prelude::*;
use anchor_lang::system_program;
use anchor_spl::token_2022::spl_token_2022::{
    extension::{
        metadata_pointer::instruction::initialize as init_metadata_pointer,
        ExtensionType,
    },
    instruction::{initialize_mint2, initialize_permanent_delegate},
    state::Mint as MintState,
};
use anchor_spl::token_interface::TokenInterface;

use crate::DECIMALS;

#[derive(Accounts)]
pub struct InitializeMint<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,

    /// CHECK: Initialized via CPI to Token-2022 with extensions.
    #[account(
        mut,
        seeds = [b"lantern_mint"],
        bump,
    )]
    pub mint: UncheckedAccount<'info>,

    /// CHECK: The vault config PDA from the rewards-vault program, used as mint authority.
    pub vault_authority: UncheckedAccount<'info>,

    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handler(ctx: Context<InitializeMint>, rewards_vault_program: Pubkey) -> Result<()> {
    let mint_key = ctx.accounts.mint.key();
    let vault_authority_key = ctx.accounts.vault_authority.key();
    let admin_key = ctx.accounts.admin.key();

    // Derive the expected vault config PDA from the rewards-vault program and
    // ensure the provided vault_authority matches it.
    let (expected_vault_authority, _) =
        Pubkey::find_program_address(&[b"vault_config"], &rewards_vault_program);
    require_keys_eq!(
        vault_authority_key,
        expected_vault_authority,
        crate::TokenError::InvalidVaultAuthority
    );

    let extensions = vec![
        ExtensionType::PermanentDelegate,
        ExtensionType::MetadataPointer,
    ];
    let space = ExtensionType::try_calculate_account_len::<MintState>(&extensions)
        .map_err(|_| error!(ErrorCode::AccountDidNotSerialize))?;

    let lamports = Rent::get()?.minimum_balance(space);

    let bump = ctx.bumps.mint;
    let signer_seeds: &[&[&[u8]]] = &[&[b"lantern_mint", &[bump]]];

    system_program::create_account(
        CpiContext::new_with_signer(
            ctx.accounts.system_program.to_account_info(),
            system_program::CreateAccount {
                from: ctx.accounts.admin.to_account_info(),
                to: ctx.accounts.mint.to_account_info(),
            },
            signer_seeds,
        ),
        lamports,
        space as u64,
        &ctx.accounts.token_program.key(),
    )?;

    let init_perm_delegate_ix = initialize_permanent_delegate(
        &ctx.accounts.token_program.key(),
        &mint_key,
        &vault_authority_key,
    )?;
    anchor_lang::solana_program::program::invoke_signed(
        &init_perm_delegate_ix,
        &[ctx.accounts.mint.to_account_info()],
        signer_seeds,
    )?;

    let init_meta_ptr_ix = init_metadata_pointer(
        &ctx.accounts.token_program.key(),
        &mint_key,
        Some(admin_key),
        Some(mint_key),
    )?;
    anchor_lang::solana_program::program::invoke_signed(
        &init_meta_ptr_ix,
        &[ctx.accounts.mint.to_account_info()],
        signer_seeds,
    )?;

    let init_mint_ix = initialize_mint2(
        &ctx.accounts.token_program.key(),
        &mint_key,
        &vault_authority_key,
        None,
        DECIMALS,
    )?;
    anchor_lang::solana_program::program::invoke_signed(
        &init_mint_ix,
        &[ctx.accounts.mint.to_account_info()],
        signer_seeds,
    )?;

    msg!("Initialized LANTERN Token-2022 mint at {}", mint_key);
    msg!("Mint authority: {}", vault_authority_key);
    msg!("Permanent delegate: {}", vault_authority_key);

    Ok(())
}
