use anchor_lang::prelude::*;

pub mod instructions;

pub use instructions::*;

declare_id!("8AxEi4RdPqkhKgVkQWvxrnHi84z73QkpEqdzYY8ryrUU");

#[program]
pub mod lantern_token {
    use super::*;

    pub fn initialize_mint(
        ctx: Context<InitializeMint>,
        rewards_vault_program: Pubkey,
    ) -> Result<()> {
        instructions::initialize_mint::handler(ctx, rewards_vault_program)
    }

    pub fn initialize_config(
        ctx: Context<InitializeConfig>,
        rewards_vault_program: Pubkey,
    ) -> Result<()> {
        instructions::initialize_config::handler(ctx, rewards_vault_program)
    }
}

#[account]
#[derive(InitSpace)]
pub struct TokenConfig {
    pub bump: u8,
    pub admin: Pubkey,
    pub mint: Pubkey,
    pub rewards_vault_program: Pubkey,
    pub total_supply: u64,
    pub decimals: u8,
}

pub const TOTAL_SUPPLY: u64 = 1_000_000_000_000_000_000; // 1B * 10^9
pub const DECIMALS: u8 = 9;

#[error_code]
pub enum TokenError {
    #[msg("Only the admin can perform this action")]
    UnauthorizedAdmin,
    #[msg("Vault authority does not match expected PDA from rewards-vault program")]
    InvalidVaultAuthority,
}
