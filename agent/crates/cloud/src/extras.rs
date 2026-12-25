//! Os extras da volta (canais do carro e rivais) e o quadro dos concorrentes: a fila no disco e
//! o envio. Contrato: `docs/formatos/EXTRAS-DA-VOLTA.md`, secção 6.
//!
//! Na pasta da sessão, ao lado das voltas normais ([`crate::voltas`]):
//! - `extras-<n>.json`: os valores do carro na volta `n` (tabela `lap_extras`);
//! - `extras-<n>.zst`: o ficheiro com os canais (bucket `telemetria`, privado do dono);
//! - `extras-desfeita-<n>`: um flashback apagou a volta: o ficheiro sai do servidor antes de
//!   ir o da que a substitui (a linha sai com a de `laps`);
//! - `concorrentes.json`: o quadro da sessão (tabela `sessao_concorrentes`).
//!
//! Seguem numa segunda passagem, só depois de a fila normal ter corrido toda sem ficar parada.
//! Nada daqui atrasa, recusa ou repete uma volta normal: uma falha pára só os extras desta
//! ronda (a de um ficheiro, por exemplo com o bucket cheio, só os ficheiros), e um servidor ainda
//! sem o bucket ou as tabelas (404) deixa-os à espera na fila.
//!
//! O que é dos **outros** carros (os rivais dentro do ficheiro e o quadro) só segue se o servidor
//! disser que o quer ([`concorrentes_ligados`]): desligado, o quadro sai do disco e os ficheiros
//! vão sem os rivais. O que é do carro do piloto segue sempre.

use std::borrow::Cow;
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use drivingai_extras::formato;
use serde_json::{Value, json};

use crate::preferencias::Falha;
use crate::voltas::{
    acabar_pasta, desfeita, desfeitas, escrever, numerados, piloto_do_token, por_mandar, sessoes,
    trancar_disco, uuid_ok, voltas,
};
use crate::{Config, Pedido, Transport};

/// Limites do servidor.
const MAX_CARRO: usize = 4_096;
const MAX_FICHEIRO: usize = 524_288;
const MAX_QUADRO: usize = 262_144;
/// Como começa um ficheiro zstd.
const ZSTD: [u8; 4] = [0x28, 0xb5, 0x2f, 0xfd];
/// Voltas de extras por ronda.
pub const POR_RONDA: usize = 10;
/// O que os extras podem ocupar no disco, em todas as sessões.
pub const MAX_BYTES: u64 = 100 * 1024 * 1024;

/// Ficheiros que se abrem numa ronda só para concluir que esperam pela resposta do servidor.
const MAX_A_ESPERA: usize = 100;

const PREFIXO: &str = "extras-";
const DESFEITA: &str = "extras-desfeita-";
const QUADRO: &str = "concorrentes.json";

fn linha_de(pasta: &Path, n: u16) -> PathBuf {
    pasta.join(format!("{PREFIXO}{n}.json"))
}

fn ficheiro_de(pasta: &Path, n: u16) -> PathBuf {
    pasta.join(format!("{PREFIXO}{n}.zst"))
}

fn marca_de(pasta: &Path, n: u16) -> PathBuf {
    pasta.join(format!("{DESFEITA}{n}"))
}

/// Tira do disco os extras da volta `n` (com o disco trancado).
pub(crate) fn apagar(pasta: &Path, n: u16) {
    let _ = fs::remove_file(linha_de(pasta, n));
    let _ = fs::remove_file(ficheiro_de(pasta, n));
}

/// Um flashback desfez a volta `n` (com o disco trancado): os extras dela saem do disco e, no
/// envio seguinte, do servidor.
pub(crate) fn desfazer(pasta: &Path, n: u16) -> io::Result<()> {
    escrever(&marca_de(pasta, n), b"")?;
    apagar(pasta, n);
    Ok(())
}

/// A volta `n` que se ia desfazer ficou no servidor: os extras que lá estão são dela.
pub(crate) fn afinal_fica(pasta: &Path, n: u16) {
    let _ = fs::remove_file(marca_de(pasta, n));
}

/// Ainda há extras, marcas ou quadro por enviar nesta pasta.
pub(crate) fn ha(pasta: &Path) -> bool {
    pasta.join(QUADRO).is_file()
        || !numerados(pasta, DESFEITA, "").is_empty()
        || !por_enviar(pasta).is_empty()
}

/// As voltas com extras no disco, por número.
fn por_enviar(pasta: &Path) -> Vec<u16> {
    let mut v = numerados(pasta, PREFIXO, ".json");
    v.extend(numerados(pasta, PREFIXO, ".zst"));
    v.sort_unstable();
    v.dedup();
    v
}

fn invalido(porque: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, porque)
}

fn com_sessao(pasta: &Path) -> io::Result<()> {
    if pasta.join("sessao.json").is_file() {
        return Ok(());
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        "sessão já não está na fila",
    ))
}

/// Põe na fila os extras de uma volta, depois dela: `carro` (o corpo de `lap_extras.carro`) e
/// `ficheiro` (LMEXT comprimido). Tudo ou nada: com um estranho, não fica nenhum dos dois.
pub fn guardar_extras(
    pasta_sessao: &Path,
    numero: u16,
    carro: Option<&Value>,
    ficheiro: Option<&[u8]>,
) -> io::Result<()> {
    let carro = carro.map(Value::to_string);
    if numero > 500
        || carro
            .as_ref()
            .is_some_and(|c| !c.starts_with('{') || c.len() > MAX_CARRO)
        || ficheiro.is_some_and(|f| f.len() > MAX_FICHEIRO || !f.starts_with(&ZSTD))
    {
        return Err(invalido("extras inválidos"));
    }
    let _disco = trancar_disco();
    com_sessao(pasta_sessao)?;
    apagar(pasta_sessao, numero);
    if let Some(c) = carro {
        escrever(&linha_de(pasta_sessao, numero), c.as_bytes())?;
    }
    if let Some(f) = ficheiro {
        escrever(&ficheiro_de(pasta_sessao, numero), f)?;
    }
    Ok(())
}

/// Guarda (ou atualiza) o quadro dos concorrentes da sessão.
pub fn guardar_concorrentes(pasta_sessao: &Path, dados: &Value) -> io::Result<()> {
    let texto = dados.to_string();
    if !dados.is_object() || texto.len() > MAX_QUADRO {
        return Err(invalido("quadro inválido"));
    }
    let _disco = trancar_disco();
    com_sessao(pasta_sessao)?;
    escrever(&pasta_sessao.join(QUADRO), texto.as_bytes())
}

/// Corta os extras no disco até caberem em `max_extras` e, com o que as voltas ocupam, em
/// `max_total`. Primeiro os ficheiros mais antigos, depois as linhas, por fim os quadros: sai
/// tudo isto antes de sair a primeira volta. Devolve quantos ficheiros saíram.
pub(crate) fn podar(fila: &Path, max_extras: u64, total: u64, max_total: u64) -> usize {
    let mut lista: Vec<(PathBuf, u64)> = Vec::new();
    let sessoes = sessoes(fila);
    let mut juntar = |p: PathBuf| {
        if let Ok(m) = fs::metadata(&p) {
            lista.push((p, m.len()));
        }
    };
    for p in &sessoes {
        for n in numerados(p, PREFIXO, ".zst") {
            juntar(ficheiro_de(p, n));
        }
    }
    for p in &sessoes {
        for n in numerados(p, PREFIXO, ".json") {
            juntar(linha_de(p, n));
        }
    }
    for p in &sessoes {
        juntar(p.join(QUADRO));
    }
    let ocupam: u64 = lista.iter().map(|(_, t)| t).sum();
    let mut a_mais = ocupam
        .saturating_sub(max_extras)
        .max(total.saturating_sub(max_total));
    let mut sairam = 0;
    let _disco = trancar_disco();
    for (p, t) in lista {
        if a_mais == 0 {
            break;
        }
        if fs::remove_file(p).is_ok() {
            a_mais = a_mais.saturating_sub(t);
            sairam += 1;
        }
    }
    sairam
}

/// O servidor quer os dados dos outros carros?
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Concorrentes {
    Sim,
    Nao,
    /// Ainda não respondeu: o que é deles fica no disco, sem sair nem se perder.
    #[default]
    PorSaber,
}

/// Pergunta ao servidor se quer os dados dos outros carros (`extras_concorrentes()`). Só um
/// `true` liga; um servidor que não conhece a pergunta (404) ou a recusa não os quer. Uma falha
/// de rede, um servidor em baixo ou a sessão expirada não são resposta.
pub fn concorrentes_ligados(
    cfg: &Config,
    t: &dyn Transport,
    access_token: &str,
) -> Result<bool, Falha> {
    let r = t.enviar(&Pedido {
        metodo: "POST",
        url: &format!("{}/rest/v1/rpc/extras_concorrentes", cfg.url()),
        bearer: Some(access_token),
        apikey: cfg.anon_key(),
        tipo: "application/json",
        cabecalhos: &[],
        corpo: b"{}",
    });
    match r {
        Ok((200..=299, corpo)) => serde_json::from_str::<Value>(&corpo)
            .map(|v| v == Value::Bool(true))
            .map_err(|_| Falha::Passageira("resposta estranha".into())),
        Ok((401, _)) => Err(Falha::Expirada),
        Ok((c @ (408 | 429), _)) => Err(Falha::Passageira(format!("o servidor respondeu {c}"))),
        Ok((400..=499, _)) => Ok(false),
        Ok((c, _)) => Err(Falha::Passageira(format!("o servidor respondeu {c}"))),
        Err(e) => Err(Falha::Passageira(e)),
    }
}

/// O que fazer a um ficheiro da fila antes de o enviar.
#[derive(Debug, PartialEq, Eq)]
enum Envio<'a> {
    Assim(&'a [u8]),
    /// Tinha rivais, e o servidor não os quer.
    Limpo(Vec<u8>),
    Esperar,
    Fora,
}

fn preparar(lido: &[u8], concorrentes: Concorrentes) -> Envio<'_> {
    if !lido.starts_with(&ZSTD) {
        return Envio::Fora;
    }
    if concorrentes == Concorrentes::Sim {
        return Envio::Assim(lido);
    }
    // Um que não se consegue ler podia levar o que não deve.
    let sem_resposta = concorrentes == Concorrentes::PorSaber;
    match formato::ler(lido) {
        Ok(f) if f.rivais.is_empty() => Envio::Assim(lido),
        _ if sem_resposta => Envio::Esperar,
        Ok(mut f) => {
            f.rivais.clear();
            formato::comprimir(&f).map_or(Envio::Fora, Envio::Limpo)
        }
        Err(_) => Envio::Fora,
    }
}

/// O que aconteceu numa ronda dos extras. À parte do das voltas: nada daqui muda o ritmo delas.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ResumoExtras {
    /// Linhas de `lap_extras` aceites.
    pub linhas: usize,
    /// Ficheiros aceites no bucket `telemetria`.
    pub ficheiros: usize,
    /// Quadros de concorrentes aceites.
    pub quadros: usize,
    /// Voltas desfeitas cujo ficheiro saiu do servidor.
    pub desfeitas: usize,
    /// Recusados de vez, ou estragados no PC: deitados fora.
    pub fora: usize,
    /// Ficheiros que foram sem os rivais e quadros apagados do PC: o servidor não os quer.
    pub sem_concorrentes: usize,
    /// A sessão do piloto expirou: renovar e tentar outra vez.
    pub sessao_expirada: bool,
    /// Ficou para depois (servidor antigo, limite, servidor em baixo, sem rede).
    pub adiado: Option<String>,
    /// Chegou ao limite da ronda: há mais para enviar já a seguir.
    pub ha_mais: bool,
}

/// Que pedido foi, para ler a resposta.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Alvo {
    Linha,
    Quadro,
    Ficheiro,
    Apagar,
}

#[derive(Debug, PartialEq, Eq)]
enum Resposta {
    Feito,
    Fora,
    /// O servidor não o quer agora.
    Guardar(String),
    /// Não chegou ao servidor.
    SemRede(String),
    Renovar,
}

/// O que fazer a seguir a um pedido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Passo {
    Feito,
    Fora,
    /// O Storage não aceita (cheio, em baixo): os ficheiros esperam por outra ronda. As tabelas
    /// continuam.
    SemFicheiros,
    /// A ronda acaba aqui (o motivo fica no resumo).
    Parar,
}

/// A tabela de respostas do contrato: vale a primeira linha que servir.
fn classificar(r: Result<(u16, String), String>, alvo: Alvo) -> Resposta {
    let (http, corpo) = match r {
        Ok((200..=299, _)) => return Resposta::Feito,
        Ok(r) => r,
        Err(e) => return Resposta::SemRede(e),
    };
    // O Storage põe muitas vezes o código verdadeiro no corpo de um 400.
    let code = match alvo {
        Alvo::Ficheiro | Alvo::Apagar if http == 400 => serde_json::from_str::<Value>(&corpo)
            .ok()
            .and_then(|v| match v.get("statusCode")? {
                Value::String(s) => s.parse().ok(),
                n => n.as_u64().and_then(|n| u16::try_from(n).ok()),
            })
            .unwrap_or(http),
        _ => http,
    };
    let c = corpo.to_ascii_lowercase();
    let guardar = || Resposta::Guardar(format!("o servidor respondeu {code}"));
    if code == 429 || c.contains("limite_envio") {
        return guardar();
    }
    if code == 409 || c.contains("duplicate") || c.contains("already exists") {
        return if alvo == Alvo::Quadro {
            Resposta::Fora
        } else {
            Resposta::Feito
        };
    }
    if code == 401 || c.contains("jwt") {
        return Resposta::Renovar;
    }
    if code == 404 || (code == 400 && c.contains("not found")) {
        return if alvo == Alvo::Apagar {
            Resposta::Feito
        } else {
            guardar()
        };
    }
    if code == 402 || code == 408 || c.contains("pgrst204") || !(400..=499).contains(&code) {
        return guardar();
    }
    Resposta::Fora
}

/// Uma ronda dos extras: chama-se só depois de [`crate::voltas::enviar_fila`] ter corrido até
/// ao fim sem ficar parado. Pára antes de um pedido novo se `parar` o disser (a app vai fechar)
/// ou se entretanto chegou à fila normal algo novo (uma volta, o resumo, as medidas).
pub fn enviar_extras(
    fila: &Path,
    cfg: &Config,
    t: &dyn Transport,
    access_token: &str,
    concorrentes: Concorrentes,
    parar: &dyn Fn() -> bool,
) -> ResumoExtras {
    let mut r = ResumoExtras::default();
    let Some(piloto) = piloto_do_token(access_token) else {
        r.sessao_expirada = true;
        return r;
    };
    // O que a passagem normal acabou de deixar para depois não prende os extras.
    let antes: HashSet<PathBuf> = sessoes(fila)
        .iter()
        .flat_map(|p| por_mandar(p).avulsos)
        .collect();
    let mut feito = Andamento::default();
    for pasta in sessoes(fila) {
        if !ha(&pasta) {
            continue;
        }
        let Some(sessao) = sessao_remota(&pasta, &piloto) else {
            continue;
        };
        let ronda = Ronda {
            fila,
            antes: &antes,
            pasta: &pasta,
            sessao: &sessao,
            piloto: &piloto,
            cfg,
            t,
            token: access_token,
            concorrentes,
            parar,
        };
        if !ronda.correr(&mut r, &mut feito) {
            return r;
        }
        acabar_pasta(&pasta);
    }
    r
}

/// O id da sessão na cloud, se já lá está e é deste piloto.
fn sessao_remota(pasta: &Path, piloto: &str) -> Option<String> {
    let doc: Value = serde_json::from_slice(&fs::read(pasta.join("sessao.json")).ok()?).ok()?;
    let id = doc.get("remota")?.as_str().filter(|s| uuid_ok(s))?;
    (doc.get("piloto")?.as_str()? == piloto).then(|| id.to_string())
}

/// O que uma ronda já fez, em todas as sessões.
#[derive(Default)]
struct Andamento {
    voltas: usize,
    /// O Storage não aceitou um: nesta ronda não vai mais nenhum.
    ficheiros_parados: bool,
    /// Ficheiros à espera de se saber se os rivais podem ir.
    a_espera: usize,
}

struct Ronda<'a> {
    fila: &'a Path,
    /// O que já estava à espera na fila normal quando a ronda começou.
    antes: &'a HashSet<PathBuf>,
    pasta: &'a Path,
    sessao: &'a str,
    piloto: &'a str,
    cfg: &'a Config,
    t: &'a dyn Transport,
    token: &'a str,
    concorrentes: Concorrentes,
    parar: &'a dyn Fn() -> bool,
}

impl Ronda<'_> {
    /// Uma sessão. `false`: a ronda acaba aqui.
    fn correr(&self, r: &mut ResumoExtras, feito: &mut Andamento) -> bool {
        // 1. As desfeitas, antes de ir a volta que as substitui.
        for n in numerados(self.pasta, DESFEITA, "") {
            // Primeiro sai a volta normal (é outra passagem).
            if feito.ficheiros_parados || desfeita(self.pasta, n) {
                continue;
            }
            match self.pedir(r, Alvo::Apagar, &self.url_ficheiro(n), b"") {
                Passo::Feito => r.desfeitas += 1,
                Passo::Fora => {
                    // Fica o que lá está: o novo também não entraria.
                    let _disco = trancar_disco();
                    apagar(self.pasta, n);
                    r.fora += 1;
                }
                Passo::SemFicheiros => {
                    feito.ficheiros_parados = true;
                    continue;
                }
                Passo::Parar => return false,
            }
            afinal_fica(self.pasta, n);
        }
        // 2 e 3. De cada volta que já seguiu, a linha e o ficheiro.
        for n in por_enviar(self.pasta) {
            let linha = self.ler(n, &linha_de(self.pasta, n), MAX_CARRO);
            let ficheiro = (!feito.ficheiros_parados)
                .then(|| self.ler(n, &ficheiro_de(self.pasta, n), MAX_FICHEIRO))
                .flatten();
            let envio = ficheiro.as_ref().map(|f| preparar(f, self.concorrentes));
            let espera = envio == Some(Envio::Esperar);
            if espera {
                feito.a_espera += 1;
                feito.ficheiros_parados |= feito.a_espera >= MAX_A_ESPERA;
            }
            if linha.is_none() && (envio.is_none() || espera) {
                continue;
            }
            if feito.voltas >= POR_RONDA {
                r.ha_mais = true;
                return false;
            }
            feito.voltas += 1;
            if let Some(lida) = linha {
                let passo = match objeto(&lida) {
                    Some(carro) => {
                        let corpo =
                            json!({ "session_id": self.sessao, "numero": n, "carro": carro });
                        let url = self.tabela("lap_extras?on_conflict=session_id,numero");
                        self.pedir(r, Alvo::Linha, &url, corpo.to_string().as_bytes())
                    }
                    None => Passo::Fora,
                };
                match passo {
                    Passo::Feito => r.linhas += 1,
                    Passo::Fora => r.fora += 1,
                    _ => return false,
                }
                self.seguiu(n, &linha_de(self.pasta, n), &lida);
            }
            if let (Some(lido), Some(envio)) = (&ficheiro, envio) {
                let limpo = matches!(envio, Envio::Limpo(_));
                let corpo = match envio {
                    Envio::Assim(b) => Some(Cow::Borrowed(b)),
                    Envio::Limpo(b) => Some(Cow::Owned(b)),
                    Envio::Esperar => continue,
                    Envio::Fora => None,
                };
                let passo = match corpo {
                    Some(c) => self.pedir(r, Alvo::Ficheiro, &self.url_ficheiro(n), &c),
                    None => Passo::Fora,
                };
                match passo {
                    Passo::Feito => {
                        r.ficheiros += 1;
                        r.sem_concorrentes += usize::from(limpo);
                    }
                    Passo::Fora => r.fora += 1,
                    Passo::SemFicheiros => {
                        feito.ficheiros_parados = true;
                        continue;
                    }
                    Passo::Parar => return false,
                }
                self.seguiu(n, &ficheiro_de(self.pasta, n), lido);
            }
        }
        // 4. O quadro, com a sessão acabada (ou parada há muito) e as voltas todas entregues.
        let tem = |marca: &str| self.pasta.join(marca).is_file();
        if self.concorrentes == Concorrentes::Nao && tem(QUADRO) {
            let _disco = trancar_disco();
            let saiu = fs::remove_file(self.pasta.join(QUADRO)).is_ok();
            r.sem_concorrentes += usize::from(saiu);
        }
        if self.concorrentes == Concorrentes::Sim
            && tem(QUADRO)
            && (tem("fechada") || tem("parada"))
            && voltas(self.pasta).is_empty()
            && desfeitas(self.pasta).is_empty()
        {
            let lido = ler_ate(&self.pasta.join(QUADRO), MAX_QUADRO).unwrap_or_default();
            let passo = match objeto(&lido) {
                Some(dados) => {
                    let corpo = json!({ "session_id": self.sessao, "dados": dados });
                    let url = self.tabela("sessao_concorrentes?on_conflict=session_id");
                    self.pedir(r, Alvo::Quadro, &url, corpo.to_string().as_bytes())
                }
                None => Passo::Fora,
            };
            match passo {
                Passo::Feito => r.quadros += 1,
                Passo::Fora => r.fora += 1,
                _ => return false,
            }
            // Só se não chegou outro mais novo durante o envio. (Um estragado sai sempre.)
            let _disco = trancar_disco();
            if lido.is_empty() || fs::read(self.pasta.join(QUADRO)).is_ok_and(|b| b == lido) {
                let _ = fs::remove_file(self.pasta.join(QUADRO));
            }
        }
        true
    }

    fn tabela(&self, resto: &str) -> String {
        format!("{}/rest/v1/{resto}", self.cfg.url())
    }

    fn url_ficheiro(&self, n: u16) -> String {
        format!(
            "{}/storage/v1/object/telemetria/{}/{}/{n}.zst",
            self.cfg.url(),
            self.piloto,
            self.sessao
        )
    }

    /// Faz o pedido e lê a resposta. Quando não é para continuar, o motivo fica em `r`.
    fn pedir(&self, r: &mut ResumoExtras, alvo: Alvo, url: &str, corpo: &[u8]) -> Passo {
        if (self.parar)() || self.chegou_mais() {
            return Passo::Parar;
        }
        let json = "application/json";
        let (metodo, tipo, cabecalho) = match alvo {
            Alvo::Linha => (
                "POST",
                json,
                Some(("Prefer", "resolution=ignore-duplicates,return=minimal")),
            ),
            Alvo::Quadro => (
                "POST",
                json,
                Some(("Prefer", "resolution=merge-duplicates,return=minimal")),
            ),
            Alvo::Ficheiro => ("POST", "application/zstd", Some(("x-upsert", "false"))),
            Alvo::Apagar => ("DELETE", json, None),
        };
        let resposta = classificar(
            self.t.enviar(&Pedido {
                metodo,
                url,
                bearer: Some(self.token),
                apikey: self.cfg.anon_key(),
                tipo,
                cabecalhos: cabecalho.as_slice(),
                corpo,
            }),
            alvo,
        );
        match resposta {
            Resposta::Feito => Passo::Feito,
            Resposta::Fora => Passo::Fora,
            // O bucket pode estar cheio com as tabelas a aceitar: os números das outras voltas e
            // os quadros não esperam por ele.
            Resposta::Guardar(m) if matches!(alvo, Alvo::Ficheiro | Alvo::Apagar) => {
                r.adiado = Some(m);
                Passo::SemFicheiros
            }
            Resposta::Guardar(m) | Resposta::SemRede(m) => {
                r.adiado = Some(m);
                Passo::Parar
            }
            Resposta::Renovar => {
                r.sessao_expirada = true;
                Passo::Parar
            }
        }
    }

    /// Chegou à fila normal algo durante esta ronda (uma volta, ou uma que se desfez; o resumo da
    /// sessão, o da equipa ou medidas por curva): é a vez dela.
    fn chegou_mais(&self) -> bool {
        sessoes(self.fila).iter().any(|p| {
            let normal = por_mandar(p);
            normal.voltas || normal.avulsos.iter().any(|a| !self.antes.contains(a))
        })
    }

    /// Os bytes de um ficheiro da volta `n`, se já é a vez dele: a volta normal seguiu e não há
    /// nada por desfazer (senão prendia-se à volta errada). Vazio: está estragado.
    fn ler(&self, n: u16, p: &Path, max: usize) -> Option<Vec<u8>> {
        let _disco = trancar_disco();
        if !p.is_file()
            || desfeita(self.pasta, n)
            || marca_de(self.pasta, n).is_file()
            || self.pasta.join(format!("volta-{n}.json")).is_file()
        {
            return None;
        }
        Some(ler_ate(p, max).unwrap_or_default())
    }

    /// Tira do disco o que acabou de seguir, se ainda for o mesmo (um flashback pode ter posto
    /// lá outro durante o envio). Um estragado sai sempre.
    fn seguiu(&self, n: u16, p: &Path, lido: &[u8]) {
        let _disco = trancar_disco();
        if !marca_de(self.pasta, n).is_file()
            && (lido.is_empty() || fs::read(p).is_ok_and(|b| b == lido))
        {
            let _ = fs::remove_file(p);
        }
    }
}

/// Lê um ficheiro da fila, se não for maior do que `max`.
fn ler_ate(p: &Path, max: usize) -> Option<Vec<u8>> {
    let m = fs::metadata(p).ok()?;
    (m.len() <= max as u64).then(|| fs::read(p).ok()).flatten()
}

fn objeto(bytes: &[u8]) -> Option<Value> {
    serde_json::from_slice::<Value>(bytes)
        .ok()
        .filter(Value::is_object)
}

#[cfg(test)]
#[path = "extras_tests.rs"]
mod tests;
