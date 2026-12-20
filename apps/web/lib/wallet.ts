"use client";
import { StellarWalletsKit, Networks } from "@creit.tech/stellar-wallets-kit";
import { defaultModules } from "@creit.tech/stellar-wallets-kit/modules/utils";
import { FREIGHTER_ID } from "@creit.tech/stellar-wallets-kit/modules/freighter";
import { Client } from "commonfund-client";
import { CONTRACT_ID, NETWORK_PASSPHRASE, RPC_URL } from "./config";

let ready = false;
function init() {
  if (ready) return;
  StellarWalletsKit.init({ modules: defaultModules(), network: Networks.TESTNET, selectedWalletId: FREIGHTER_ID });
  ready = true;
}

/** Freighter (ya da kitteki başka bir cüzdan) ile bağlanır. */
export async function connect(): Promise<string> {
  init();
  const { address } = await StellarWalletsKit.authModal();
  return address;
}

/** Bağlı cüzdanla imzalayan kontrat istemcisi; adres yoksa salt okunur. */
export function contract(address?: string) {
  init();
  return new Client({
    contractId: CONTRACT_ID,
    networkPassphrase: NETWORK_PASSPHRASE,
    rpcUrl: RPC_URL,
    publicKey: address,
    signTransaction: async (xdr: string) => {
      const r = await StellarWalletsKit.signTransaction(xdr, { networkPassphrase: NETWORK_PASSPHRASE, address });
      return { signedTxXdr: r.signedTxXdr, signerAddress: r.signerAddress };
    },
  });
}
