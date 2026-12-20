"use client";
import { useCallback, useEffect, useState } from "react";
import type { Group, Member, Coverage } from "commonfund-client";
import { connect, contract } from "@/lib/wallet";
import { UNIT } from "@/lib/config";

const usdc = (v: bigint) => (Number(v) / Number(UNIT)).toLocaleString("tr-TR", { maximumFractionDigits: 2 });
const short = (a: string) => `${a.slice(0, 4)}…${a.slice(-4)}`;

type Row = { addr: string; m: Member; c: Coverage };

export default function App() {
  const [me, setMe] = useState<string>();
  const [groupId, setGroupId] = useState(1);
  const [group, setGroup] = useState<Group>();
  const [rows, setRows] = useState<Row[]>([]);
  const [busy, setBusy] = useState<string>();
  const [msg, setMsg] = useState<string>();
  const [now, setNow] = useState(0);

  const load = useCallback(async () => {
    const c = contract();
    const g = (await c.status({ group_id: groupId })).result;
    if (g.isErr()) {
      setGroup(undefined);
      setRows([]);
      return;
    }
    const grp = g.unwrap();
    setGroup(grp);
    setRows(
      await Promise.all(
        grp.members.map(async (addr) => ({
          addr,
          m: (await c.member({ group_id: groupId, addr })).result.unwrap(),
          c: (await c.coverage({ group_id: groupId, member: addr })).result.unwrap(),
        })),
      ),
    );
  }, [groupId]);

  useEffect(() => {
    const tick = () => setNow(Math.floor(Date.now() / 1000));
    const first = setTimeout(() => {
      tick();
      void load();
    }, 0);
    const t = setInterval(() => {
      tick();
      void load();
    }, 10_000);
    return () => {
      clearTimeout(first);
      clearInterval(t);
    };
  }, [load]);

  async function run(label: string, fn: () => Promise<{ signAndSend: () => Promise<unknown> }>) {
    setBusy(label);
    setMsg(undefined);
    try {
      await (await fn()).signAndSend();
      setMsg(`${label}: tamam`);
      await load();
    } catch (e) {
      setMsg(`${label}: ${String(e).slice(0, 160)}`);
    } finally {
      setBusy(undefined);
    }
  }

  const due = group ? Number(group.start_ts) + (group.round + 1) * Number(group.params.period_secs) : 0;
  const late = group ? now > due + Number(group.params.grace_secs) : false;
  const mine = rows.find((r) => r.addr === me);
  const c = contract(me);

  return (
    <main className="mx-auto max-w-4xl p-6">
      <header className="mb-8 flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-bold">CommonFund</h1>
          <p className="text-muted">Hayatın büyük anları için birlikte biriktir.</p>
        </div>
        {me ? (
          <span className="rounded-full bg-light px-4 py-2 text-sm">{short(me)}</span>
        ) : (
          <button className="rounded-full bg-primary px-4 py-2 text-white" onClick={async () => setMe(await connect())}>
            Cüzdanı bağla
          </button>
        )}
      </header>

      <section className="mb-6 flex items-center gap-3">
        <label className="text-muted">Grup</label>
        <input
          type="number"
          min={1}
          value={groupId}
          onChange={(e) => setGroupId(Number(e.target.value))}
          className="w-24 rounded border border-line px-3 py-1"
        />
      </section>

      {!group ? (
        <p className="text-muted">Grup bulunamadı.</p>
      ) : (
        <>
          <section className="mb-6 grid grid-cols-2 gap-4 sm:grid-cols-4">
            <Stat label="Durum" value={{ Forming: "Üyeler katılıyor", Lottery: "Kura", Active: "Döngü sürüyor", Completed: "Tamamlandı" }[group.status.tag]} />
            <Stat label="Tur" value={`${Math.min(group.round + 1, group.params.max_members)} / ${group.params.max_members}`} />
            <Stat label="Taksit" value={`${usdc(group.params.installment)} USDC`} />
            <Stat
              label="Son ödeme"
              value={group.status.tag === "Active" ? (now <= due ? `${due - now} sn` : late ? "Ek süre doldu" : "Ek süre") : "—"}
            />
          </section>

          <section className="mb-6 overflow-hidden rounded-xl border border-line">
            <table className="w-full text-sm">
              <thead className="bg-surface text-left text-muted">
                <tr>
                  <th className="p-3">Üye</th>
                  <th className="p-3">Sıra</th>
                  <th className="p-3">Bu tur</th>
                  <th className="p-3">Güvence / kalan borç</th>
                  <th className="p-3"></th>
                </tr>
              </thead>
              <tbody>
                {rows.map(({ addr, m, c: cov }) => {
                  const paid = m.paid_rounds > group.round;
                  const state = paid ? ["Ödendi", "text-paid"] : late ? ["Gecikti", "text-late"] : ["Bekliyor", "text-pending"];
                  return (
                    <tr key={addr} className="border-t border-line">
                      <td className="p-3">{addr === me ? "Sen" : short(addr)}{m.has_won && " · potu aldı"}</td>
                      <td className="p-3">{m.slot > 1000 ? "—" : `${m.slot + 1}. ay`}</td>
                      <td className={`p-3 font-medium ${state[1]}`}>{group.status.tag === "Active" ? state[0] : "—"}</td>
                      <td className="p-3">
                        {usdc(cov.total)} / {usdc(cov.required)} USDC
                      </td>
                      <td className="p-3 text-right">
                        {group.status.tag === "Active" && !paid && late && me && (
                          <button
                            className="rounded bg-late px-3 py-1 text-white"
                            disabled={!!busy}
                            onClick={() => run("Tahsil et", () => c.liquidate_missed({ group_id: groupId, member: addr, caller: me }))}
                          >
                            Tahsil et
                          </button>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </section>

          {me && (
            <section className="flex flex-wrap gap-3">
              {!mine && group.status.tag === "Forming" && (
                <Action busy={busy} label="Katıl" onClick={() => run("Katıl", () => c.join({ group_id: groupId, member: me }))} />
              )}
              {mine && group.status.tag === "Active" && mine.m.paid_rounds <= group.round && (
                <Action busy={busy} label="Taksiti öde" onClick={() => run("Taksiti öde", () => c.pay_installment({ group_id: groupId, member: me }))} />
              )}
              {group.status.tag !== "Completed" && (
                <Action busy={busy} label="Turu kapat" onClick={() => run("Turu kapat", () => c.draw({ group_id: groupId }))} />
              )}
              {group.status.tag === "Active" && group.round >= group.params.max_members && (
                <Action busy={busy} label="Döngüyü kapat" onClick={() => run("Döngüyü kapat", () => c.complete_cycle({ group_id: groupId }))} />
              )}
            </section>
          )}
          {msg && <p className="mt-4 text-sm text-muted">{msg}</p>}
          <p className="mt-8 text-xs text-muted">Güvenceler ~ tahmini kazanç elde eder; kesin oran vaat edilmez.</p>
        </>
      )}
    </main>
  );
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-xl bg-surface p-4">
      <div className="text-xs text-muted">{label}</div>
      <div className="mt-1 font-semibold">{value}</div>
    </div>
  );
}

function Action({ label, onClick, busy }: { label: string; onClick: () => void; busy?: string }) {
  return (
    <button className="rounded-full bg-primary px-5 py-2 text-white disabled:opacity-50" disabled={!!busy} onClick={onClick}>
      {busy === label ? "İmza bekleniyor…" : label}
    </button>
  );
}
