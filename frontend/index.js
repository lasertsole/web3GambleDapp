const { Keypair } = require("@solana/web3.js");

const wallet = new Keypair();

console.log("pubkey:", wallet.publicKey.toBase58());
console.log("secret:", Buffer.from(wallet.secretKey).toString("base64"));