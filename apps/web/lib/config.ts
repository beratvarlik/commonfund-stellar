import { networks } from "commonfund-client";

export const RPC_URL = process.env.NEXT_PUBLIC_RPC_URL ?? "https://soroban-testnet.stellar.org";
export const NETWORK_PASSPHRASE = networks.testnet.networkPassphrase;
export const CONTRACT_ID = process.env.NEXT_PUBLIC_COMMONFUND_CONTRACT_ID ?? networks.testnet.contractId;
export const USDC_CONTRACT_ID = process.env.NEXT_PUBLIC_USDC_CONTRACT_ID ?? "";
export const USDC_ISSUER = process.env.NEXT_PUBLIC_USDC_ISSUER ?? "";

/** USDC 7 ondalıklıdır. */
export const UNIT = 10_000_000n;
