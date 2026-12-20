/** Yerel Bekçi (demo, 60 sn dönem): `pnpm keeper` */
import { runKeeper } from "../lib/keeper";

process.loadEnvFile(`${__dirname}/../.env.local`);
const secret = process.env.KEEPER_SECRET_KEY;
if (!secret) throw new Error("KEEPER_SECRET_KEY .env.local içinde tanımlı değil");
const INTERVAL_MS = Number(process.env.KEEPER_INTERVAL_MS ?? 10_000);

async function tick() {
  const log = await runKeeper(secret!);
  for (const a of log) {
    const who = a.target ? ` ${a.target.slice(0, 6)}…` : "";
    console.log(`${new Date().toLocaleTimeString("tr-TR")} grup ${a.group}: ${a.action}${who} ${a.ok ? "✓" : `✗ ${a.error}`}`);
  }
}

console.log("Bekçi çalışıyor…");
void tick();
setInterval(tick, INTERVAL_MS);
