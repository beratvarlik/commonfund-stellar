/**
 * Bekçi: ödeme tarihlerini izler, gecikmede `liquidate_missed`, tur
 * dolunca `draw`, döngü bitince `complete_cycle` çağırır.
 *
 * Kontrat permissionless olduğu için Bekçi yalnızca bir kolaylıktır; aynı
 * çağrıları arayüzdeki "Tahsil et" butonuyla herkes yapabilir. İmzalama
 * anahtarı yalnızca ödül alan, fon tutmayan ayrı bir testnet hesabıdır.
 */
import { Keypair } from "@stellar/stellar-sdk";
import { basicNodeSigner } from "@stellar/stellar-sdk/contract";
import { Client } from "commonfund-client";
import { CONTRACT_ID, NETWORK_PASSPHRASE, RPC_URL } from "./config";

export type KeeperAction = { group: number; action: string; target?: string; ok: boolean; error?: string };

function clientFor(secret: string) {
  const kp = Keypair.fromSecret(secret);
  const signer = basicNodeSigner(kp, NETWORK_PASSPHRASE);
  return {
    address: kp.publicKey(),
    client: new Client({
      contractId: CONTRACT_ID,
      networkPassphrase: NETWORK_PASSPHRASE,
      rpcUrl: RPC_URL,
      publicKey: kp.publicKey(),
      signTransaction: signer.signTransaction,
      signAuthEntry: signer.signAuthEntry,
    }),
  };
}

async function send(
  log: KeeperAction[],
  group: number,
  action: string,
  target: string | undefined,
  build: () => Promise<{ signAndSend: () => Promise<unknown> }>,
) {
  try {
    const tx = await build();
    await tx.signAndSend();
    log.push({ group, action, target, ok: true });
  } catch (e) {
    log.push({ group, action, target, ok: false, error: String(e).slice(0, 200) });
  }
}

/** Bütün grupları bir kez tarar ve gereken çağrıları yapar. */
export async function runKeeper(secret: string, maxGroups = 50): Promise<KeeperAction[]> {
  const { address, client } = clientFor(secret);
  const log: KeeperAction[] = [];
  const now = BigInt(Math.floor(Date.now() / 1000));

  for (let id = 1; id <= maxGroups; id++) {
    const res = (await client.status({ group_id: id })).result;
    if (res.isErr()) break; // GroupNotFound: daha fazla grup yok
    const g = res.unwrap();
    const n = g.params.max_members;

    if (g.status.tag === "Lottery") {
      const end = g.lottery_start + 2n * g.params.period_secs;
      if (now >= end) await send(log, id, "draw (kura)", undefined, () => client.draw({ group_id: id }));
      continue;
    }
    if (g.status.tag !== "Active") continue;

    if (g.round >= n) {
      await send(log, id, "complete_cycle", undefined, () => client.complete_cycle({ group_id: id }));
      continue;
    }

    const due = g.start_ts + BigInt(g.round + 1) * g.params.period_secs;
    let unpaid = 0;
    for (const addr of g.members) {
      const m = (await client.member({ group_id: id, addr })).result.unwrap();
      if (m.paid_rounds > g.round) continue;
      unpaid++;
      if (now > due + g.params.grace_secs) {
        await send(log, id, "liquidate_missed", addr, () =>
          client.liquidate_missed({ group_id: id, member: addr, caller: address }),
        );
        unpaid--;
      }
    }
    if (unpaid === 0) await send(log, id, "draw", undefined, () => client.draw({ group_id: id }));
  }
  return log;
}
