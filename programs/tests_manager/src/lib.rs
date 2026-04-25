use anchor_lang::prelude::*;

declare_id!("Fc4PmsTur1DZFnoeM2m939PHFF2ryj9Fg6PztidQ5LXU");

// Keep this small for beginner projects.
pub const MAX_TITLE_LEN: usize = 64;

#[program]
pub mod tests_manager {
    use super::*;

    /// Create a new `Test` for the signer.
    ///
    /// - Assigns a unique ID using a simple on-chain counter (`Config.next_id`)
    /// - Stores `owner`, `title`, `score`, and `created_at`
    pub fn create_test(ctx: Context<CreateTest>, title: String, score: u8) -> Result<()> {
        require!(
            title.as_bytes().len() <= MAX_TITLE_LEN,
            TestsManagerError::TitleTooLong
        );

        let now = Clock::get()?.unix_timestamp;

        // Read + increment the counter
        let config = &mut ctx.accounts.config;
        let id = config.next_id;
        config.next_id = config
            .next_id
            .checked_add(1)
            .ok_or(TestsManagerError::IdOverflow)?;

        let test = &mut ctx.accounts.test;
        test.id = id;
        test.owner = ctx.accounts.owner.key();
        test.title = title;
        test.score = score;
        test.created_at = now;

        emit!(TestCreated {
            id,
            owner: test.owner,
            score: test.score,
            created_at: test.created_at,
        });

        Ok(())
    }

    /// Update an existing `Test`.
    /// Only the original `owner` can update.
    pub fn update_test(ctx: Context<UpdateTest>, title: String, score: u8) -> Result<()> {
        require!(
            title.as_bytes().len() <= MAX_TITLE_LEN,
            TestsManagerError::TitleTooLong
        );

        let test = &mut ctx.accounts.test;
        test.title = title;
        test.score = score;

        emit!(TestUpdated {
            id: test.id,
            owner: test.owner,
            score: test.score,
        });

        Ok(())
    }

    /// Delete (close) a `Test` account.
    /// Only the `owner` can delete.
    pub fn delete_test(_ctx: Context<DeleteTest>) -> Result<()> {
        // The account is closed automatically by the `close = owner` constraint.
        Ok(())
    }

    /// "Get" a single test by (owner, id).
    ///
    /// On Solana, programs can't return data directly to the caller.
    /// Instead, clients typically fetch accounts via RPC.
    ///
    /// This instruction is a beginner-friendly pattern that:
    /// - Verifies the PDA is correct
    /// - Emits an event with the test fields
    pub fn get_test(ctx: Context<GetTest>, _id: u64) -> Result<()> {
        let test = &ctx.accounts.test;
        emit!(TestFetched {
            id: test.id,
            owner: test.owner,
            title: test.title.clone(),
            score: test.score,
            created_at: test.created_at,
        });
        Ok(())
    }

    /// "Get all tests for a user".
    ///
    /// Programs can't scan the chain for "all accounts owned by X".
    /// That kind of search is done off-chain (RPC filters).
    ///
    /// This instruction demonstrates the concept by letting the client pass
    /// candidate `Test` accounts in `remaining_accounts`. The program:
    /// - Attempts to deserialize each as a `Test`
    /// - Emits events for the ones that belong to `owner`
    pub fn get_user_tests(ctx: Context<GetUserTests>, owner: Pubkey) -> Result<()> {
        for account_info in ctx.remaining_accounts.iter() {
            // Skip accounts not owned by this program.
            if account_info.owner != ctx.program_id {
                continue;
            }

            // Try to deserialize as a `Test` account (checks discriminator too).
            let mut data: &[u8] = &account_info.try_borrow_data()?;
            let Ok(test_account) = Test::try_deserialize(&mut data) else {
                continue;
            };

            if test_account.owner == owner {
                emit!(UserTestFetched {
                    id: test_account.id,
                    owner: test_account.owner,
                    title: test_account.title.clone(),
                    score: test_account.score,
                    created_at: test_account.created_at,
                });
            }
        }
        Ok(())
    }
}

// -----------------------------
// Accounts (on-chain state)
// -----------------------------

/// Global config that stores the next unique ID.
///
/// This is the simplest way to generate unique IDs on-chain.
#[account]
pub struct Config {
    pub next_id: u64,
}

impl Config {
    pub const SEED: &'static [u8] = b"config";
    pub const SIZE: usize = 8 + 8; // discriminator + next_id
}

/// One "test record" owned by a user.
#[account]
pub struct Test {
    pub id: u64,
    pub owner: Pubkey,
    pub title: String,
    pub score: u8,
    pub created_at: i64,
}

impl Test {
    pub const SEED: &'static [u8] = b"test";
    pub const SIZE: usize = 8  // discriminator
        + 8                   // id
        + 32                  // owner
        + 4 + MAX_TITLE_LEN   // title (Anchor: 4-byte length + bytes)
        + 1                   // score
        + 8; // created_at
}

// -----------------------------
// Instruction contexts
// -----------------------------

#[derive(Accounts)]
pub struct CreateTest<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,

    // Create the config once (first `create_test` call) and reuse it forever.
    // This keeps the UX simple: no separate initialize instruction.
    #[account(
        init_if_needed,
        payer = owner,
        space = Config::SIZE,
        seeds = [Config::SEED],
        bump
    )]
    pub config: Account<'info, Config>,

    #[account(
        init,
        payer = owner,
        space = Test::SIZE,
        seeds = [Test::SEED, owner.key().as_ref(), &config.next_id.to_le_bytes()],
        bump
    )]
    pub test: Account<'info, Test>,

    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(id: u64)]
pub struct UpdateTest<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,

    #[account(
        mut,
        seeds = [Test::SEED, owner.key().as_ref(), &id.to_le_bytes()],
        bump,
        constraint = test.owner == owner.key() @ TestsManagerError::NotOwner,
        constraint = test.id == id @ TestsManagerError::IdMismatch
    )]
    pub test: Account<'info, Test>,
}

#[derive(Accounts)]
#[instruction(id: u64)]
pub struct DeleteTest<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,

    #[account(
        mut,
        seeds = [Test::SEED, owner.key().as_ref(), &id.to_le_bytes()],
        bump,
        close = owner,
        constraint = test.owner == owner.key() @ TestsManagerError::NotOwner,
        constraint = test.id == id @ TestsManagerError::IdMismatch
    )]
    pub test: Account<'info, Test>,
}

#[derive(Accounts)]
#[instruction(id: u64)]
pub struct GetTest<'info> {
    /// The original owner of the test (does not need to sign).
    /// We keep this in the PDA seeds so `get_test(owner, id)` is deterministic.
    pub owner: UncheckedAccount<'info>,

    #[account(
        seeds = [Test::SEED, owner.key().as_ref(), &id.to_le_bytes()],
        bump,
        constraint = test.id == id @ TestsManagerError::IdMismatch,
        constraint = test.owner == owner.key() @ TestsManagerError::OwnerMismatch
    )]
    pub test: Account<'info, Test>,
}

#[derive(Accounts)]
pub struct GetUserTests {
    // No fixed accounts. The client passes candidate test accounts in `remaining_accounts`.
}

// -----------------------------
// Events (optional "return data")
// -----------------------------

#[event]
pub struct TestCreated {
    pub id: u64,
    pub owner: Pubkey,
    pub score: u8,
    pub created_at: i64,
}

#[event]
pub struct TestUpdated {
    pub id: u64,
    pub owner: Pubkey,
    pub score: u8,
}

#[event]
pub struct TestFetched {
    pub id: u64,
    pub owner: Pubkey,
    pub title: String,
    pub score: u8,
    pub created_at: i64,
}

#[event]
pub struct UserTestFetched {
    pub id: u64,
    pub owner: Pubkey,
    pub title: String,
    pub score: u8,
    pub created_at: i64,
}

// -----------------------------
// Errors
// -----------------------------

#[error_code]
pub enum TestsManagerError {
    #[msg("Title is too long.")]
    TitleTooLong,
    #[msg("Only the owner can perform this action.")]
    NotOwner,
    #[msg("Provided id does not match the account.")]
    IdMismatch,
    #[msg("Provided owner does not match the account.")]
    OwnerMismatch,
    #[msg("Unique id counter overflowed.")]
    IdOverflow,
}
