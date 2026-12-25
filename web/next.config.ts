import type { NextConfig } from "next";

// Só para os testes ponta a ponta: a conversa por voz a fingir (src/lib/conversa-simulada.ts).
const conversaSimulada = process.env.CONVERSA_SIMULADA === "1";
if (conversaSimulada && process.env.VERCEL) throw new Error("CONVERSA_SIMULADA é só para testes locais: nunca na Vercel.");

// Cabeçalhos de segurança (a CSP, com nonce por pedido, está em src/lib/csp.ts).
const nextConfig: NextConfig = {
  poweredByHeader: false,
  // Fica escrito no código ao compilar: vazio, o adaptador a fingir nem entra no site.
  env: { CONVERSA_SIMULADA: conversaSimulada ? "1" : "" },
  async headers() {
    return [
      {
        source: "/:path*",
        headers: [
          { key: "X-Frame-Options", value: "DENY" },
          { key: "X-Content-Type-Options", value: "nosniff" },
          { key: "Referrer-Policy", value: "strict-origin-when-cross-origin" },
          { key: "Permissions-Policy", value: "camera=(), microphone=(self), geolocation=()" },
          { key: "Cross-Origin-Opener-Policy", value: "same-origin" },
          // Sem includeSubDomains/preload até o domínio e todos os subdomínios estarem em HTTPS.
          { key: "Strict-Transport-Security", value: "max-age=63072000" },
        ],
      },
    ];
  },
  // Sem cacheComponents: cada página é feita no pedido (nonce da CSP por pedido).
  turbopack: {
    rules: {
      "*.css": {
        loaders: ["@tailwindcss/turbopack"],
        as: "*.css",
      },
    },
  },
};

export default nextConfig;
