"use client";
import dynamic from "next/dynamic";

// Cüzdan kiti tarayıcı API'lerine ihtiyaç duyar: yalnızca istemcide yüklenir.
const App = dynamic(() => import("@/components/App"), { ssr: false });

export default function Page() {
  return <App />;
}
