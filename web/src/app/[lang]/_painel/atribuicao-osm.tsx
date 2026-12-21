const OSM_COPYRIGHT = "https://www.openstreetmap.org/copyright";
/** Os traçados derivados, públicos (ver docs/legal/marcas-e-licencas.md): o mesmo ficheiro que o site usa. */
const DADOS = "/dados/pistas-osm.json";

/** Atribuição do OpenStreetMap (ODbL), visível sempre que o traçado real aparece (ver
 *  docs/legal/marcas-e-licencas.md). Usada no mapa da sessão e no do Duelo. */
export function AtribuicaoOsm({ t }: { t: { contribuidores: string; dados: string } }) {
  return (
    <p className="text-sm text-texto-3">
      © <a href={OSM_COPYRIGHT} className="underline" target="_blank" rel="noopener noreferrer">{t.contribuidores}</a>
      {" · "}
      <a href={DADOS} className="underline">{t.dados}</a>
    </p>
  );
}
