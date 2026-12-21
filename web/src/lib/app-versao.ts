// Versão publicada da app LapsMate para Windows (passo 1.10): lida do `latest.json` que o
// workflow `release-app` publica no GitHub Releases (o mesmo que a app usa para se atualizar;
// gerado por scripts/latest_json.py). Só se aceita um instalador deste repositório, com o
// endereço exato que o workflow cria; tudo o resto conta como "sem versão" (em preparação).
// Só dados: lido pelos testes (node --test) e pelo servidor.

export const REPO_APP = "DiogoMonteiroHN/DrivingAI";
export const LATEST_JSON = `https://github.com/${REPO_APP}/releases/latest/download/latest.json`;

export type VersaoApp = { versao: string; url: string };

const SEMVER = /^\d{1,4}\.\d{1,4}\.\d{1,4}$/;
const INSTALADOR = /^[A-Za-z0-9._-]{1,100}-setup\.exe$/;

/** A versão e o endereço do instalador, ou null se o `latest.json` não serve. */
export function lerVersaoApp(json: unknown): VersaoApp | null {
  if (!json || typeof json !== "object" || Array.isArray(json)) return null;
  const j = json as Record<string, unknown>;
  const versao = typeof j.version === "string" ? j.version.replace(/^v/, "") : "";
  if (!SEMVER.test(versao)) return null;
  const plataformas = j.platforms && typeof j.platforms === "object" ? j.platforms as Record<string, unknown> : {};
  const p = (plataformas["windows-x86_64-nsis"] ?? plataformas["windows-x86_64"]) as Record<string, unknown> | undefined;
  const url = typeof p?.url === "string" ? p.url : "";
  const base = `https://github.com/${REPO_APP}/releases/download/app-v${versao}/`;
  if (!url.startsWith(base) || !INSTALADOR.test(url.slice(base.length))) return null;
  return { versao, url };
}
