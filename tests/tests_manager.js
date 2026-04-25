const anchor = require("@coral-xyz/anchor");
const { expect } = require("chai");

const CONFIG_SEED = Buffer.from("config");
const TEST_SEED = Buffer.from("test");

function u64ToLeBytes(value) {
  const buffer = Buffer.alloc(8);
  buffer.writeBigUInt64LE(BigInt(value));
  return buffer;
}

describe("tests_manager", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const program = anchor.workspace.TestsManager;
  const owner = provider.wallet.publicKey;

  it("creates, updates, fetches, lists, and deletes tests", async () => {
    // 1) Derive the Config PDA
    const [configPda] = anchor.web3.PublicKey.findProgramAddressSync(
      [CONFIG_SEED],
      program.programId,
    );

    // 2) Create first test (id = 0)
    const firstId = 0n;
    const [test0Pda] = anchor.web3.PublicKey.findProgramAddressSync(
      [TEST_SEED, owner.toBuffer(), u64ToLeBytes(firstId)],
      program.programId,
    );

    await program.methods
      .createTest("Intro to Anchor", 95)
      .accounts({
        owner,
        config: configPda,
        test: test0Pda,
        systemProgram: anchor.web3.SystemProgram.programId,
      })
      .rpc();

    const test0 = await program.account.test.fetch(test0Pda);
    expect(test0.id.toNumber()).to.equal(0);
    expect(test0.owner.toBase58()).to.equal(owner.toBase58());
    expect(test0.title).to.equal("Intro to Anchor");
    expect(test0.score).to.equal(95);

    // 3) Create second test (id = Config.next_id)
    const config = await program.account.config.fetch(configPda);
    const secondId = BigInt(config.nextId.toString()); // should be 1

    const [test1Pda] = anchor.web3.PublicKey.findProgramAddressSync(
      [TEST_SEED, owner.toBuffer(), u64ToLeBytes(secondId)],
      program.programId,
    );

    await program.methods
      .createTest("Rust basics", 88)
      .accounts({
        owner,
        config: configPda,
        test: test1Pda,
        systemProgram: anchor.web3.SystemProgram.programId,
      })
      .rpc();

    const test1 = await program.account.test.fetch(test1Pda);
    expect(test1.id.toNumber()).to.equal(1);
    expect(test1.title).to.equal("Rust basics");

    // 4) Update test #1
    await program.methods
      .updateTest(new anchor.BN(1), "Rust basics (updated)", 91)
      .accounts({
        owner,
        test: test1Pda,
      })
      .rpc();

    const updated = await program.account.test.fetch(test1Pda);
    expect(updated.title).to.equal("Rust basics (updated)");
    expect(updated.score).to.equal(91);

    // 5) "Get" a test via the on-chain instruction (emits event)
    await program.methods
      .getTest(new anchor.BN(1))
      .accounts({
        owner,
        test: test1Pda,
      })
      .rpc();

    // 6) List all tests for owner (recommended off-chain RPC filter)
    // Owner field offset = 8 (discriminator) + 8 (id) = 16
    const testsForOwner = await program.account.test.all([
      {
        memcmp: {
          offset: 16,
          bytes: owner.toBase58(),
        },
      },
    ]);

    expect(testsForOwner.length).to.equal(2);

    // 7) "Get user tests" via on-chain instruction (client passes candidate accounts)
    await program.methods
      .getUserTests(owner)
      .remainingAccounts([
        { pubkey: test0Pda, isSigner: false, isWritable: false },
        { pubkey: test1Pda, isSigner: false, isWritable: false },
      ])
      .rpc();

    // 8) Delete test #0
    await program.methods
      .deleteTest(new anchor.BN(0))
      .accounts({
        owner,
        test: test0Pda,
      })
      .rpc();

    // After deletion, fetching should fail
    try {
      await program.account.test.fetch(test0Pda);
      expect.fail("Expected fetch to fail because the account was deleted");
    } catch {
      // ok
    }
  });
});

