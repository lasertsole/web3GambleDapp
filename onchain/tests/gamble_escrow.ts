import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { GambleEscrow } from "../target/types/gamble_escrow";
import assert from "assert";

describe("gamble_escrow", () => {
  anchor.setProvider(anchor.AnchorProvider.env());
  const program = anchor.workspace.GambleEscrow as Program<GambleEscrow>;
  const provider = anchor.getProvider() as anchor.AnchorProvider;
  const authority = (provider.wallet as anchor.Wallet).payer;

  const roomId = Array.from({ length: 32 }, (_, i) => i as number);
  const [roomPda] = anchor.web3.PublicKey.findProgramAddressSync(
    [Buffer.from("room"), Buffer.from(roomId)],
    program.programId
  );

  it("creates room and stakes two players", async () => {
    const buyIn = new anchor.BN(0.01 * anchor.web3.LAMPORTS_PER_SOL);
    await program.methods
      .createRoom(roomId, buyIn)
      .accounts({ authority: authority.publicKey, room: roomPda })
      .rpc();

    for (let i = 0; i < 2; i++) {
      const player = anchor.web3.Keypair.generate();
      const signature = await provider.connection.requestAirdrop(
        player.publicKey,
        0.05 * anchor.web3.LAMPORTS_PER_SOL
      );
      await provider.connection.confirmTransaction(signature);

      await program.methods
        .joinAndStake(roomId)
        .accounts({ player: player.publicKey, room: roomPda })
        .signers([player])
        .rpc();
    }

    const room = await program.account.room.fetch(roomPda);
    assert.equal(room.balance.toNumber(), buyIn.muln(2).toNumber());
  });

  it("rejects settle from non-authority", async () => {
    const intruder = anchor.web3.Keypair.generate();
    await assert.rejects(
      program.methods
        .settle(roomId, [], [])
        .accounts({ authority: intruder.publicKey, room: roomPda })
        .signers([intruder])
        .rpc()
    );
  });

  it("rejects amount mismatch", async () => {
    await assert.rejects(
      program.methods
        .settle(roomId, [authority.publicKey], [new anchor.BN(1)])
        .accounts({ authority: authority.publicKey, room: roomPda })
        .remainingAccounts([
          { pubkey: authority.publicKey, isSigner: false, isWritable: true },
        ])
        .rpc()
    );
  });
});
