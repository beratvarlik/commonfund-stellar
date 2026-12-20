import { runKeeper } from "@/lib/keeper";

/** Vercel Cron tetikler: `Authorization: Bearer $CRON_SECRET`. */
export async function GET(request: Request) {
  const auth = request.headers.get("authorization");
  if (!process.env.CRON_SECRET || auth !== `Bearer ${process.env.CRON_SECRET}`) {
    return new Response("Unauthorized", { status: 401 });
  }
  const secret = process.env.KEEPER_SECRET_KEY;
  if (!secret) return new Response("KEEPER_SECRET_KEY missing", { status: 500 });
  const actions = await runKeeper(secret);
  return Response.json({ actions });
}
