import type { Metadata } from "next";
import Footer from "@/components/Footer";
import OtherWork from "@/components/OtherWork";
import PageHeader from "@/components/PageHeader";
import { OPEN_GRAPH } from "@/lib/openGraph";

export const metadata: Metadata = {
  title: "Other work, Spiral",
  description: "Client and studio work outside the Spiral Collection apps.",
  alternates: { canonical: "/work/" },
  openGraph: { ...OPEN_GRAPH, url: "/work/" },
};

export default function WorkPage() {
  return (
    <>
      <PageHeader />
      <main id="content" className="page">
        <OtherWork />
      </main>
      <Footer />
    </>
  );
}
