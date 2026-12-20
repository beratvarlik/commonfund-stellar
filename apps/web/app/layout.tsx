import type { Metadata } from "next";
import "./globals.css";

export const metadata: Metadata = {
  title: "CommonFund — birlikte biriktir",
  description: "Hayatın büyük anları için birlikte biriktir. Güvenini kendin kazan, paranı kod korusun.",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="tr">
      <body className="min-h-screen antialiased">{children}</body>
    </html>
  );
}
