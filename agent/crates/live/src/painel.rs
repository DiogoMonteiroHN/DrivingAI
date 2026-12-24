//! Painel "Pneus e condições" do ecrã ao vivo: o que o jogo diz dos pneus, do tempo, do
//! combustível, da bateria e dos danos.
//!
//! São dados lentos: não vão no instante que sai 25 vezes por segundo. O pipeline monta o
//! painel no máximo duas vezes por segundo, só o publica quando muda, e o servidor manda-o a
//! cada ecrã num evento à parte (`event: painel`). Um ecrã que se liga a meio recebe logo o
//! último. Se o jogo deixa de dar sinal durante [`SEM_SINAL`], vai um painel vazio: o ecrã
//! nunca fica com um valor velho. (Se só deixar de vir uma parte, é o pipeline que a tira.)
//!
//! Aqui só há números já arredondados e verificados por quem os lê (`None` = o jogo não o
//! disse): o que falta não vai no JSON e a página esconde-o ou mostra "—".

use std::fmt::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::snapshot::{num, text};

/// Sem um pacote do jogo durante este tempo, o painel fica vazio.
pub const SEM_SINAL: Duration = Duration::from_secs(5);
/// Mudanças de tempo mostradas da previsão.
pub const MAX_MUDANCAS: usize = 3;
/// Danos mostrados ao mesmo tempo (os maiores).
pub const MAX_DANOS: usize = 6;

/// Um pneu. `None` = o jogo não o disse, ou não o conta nesta sessão.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Roda {
    pub desgaste_pct: Option<u8>,
    /// Temperatura interior (a que interessa para gerir o pneu).
    pub interior_c: Option<u8>,
    pub superficie_c: Option<u8>,
    /// Pressão em décimas de psi.
    pub pressao_dpsi: Option<u16>,
    /// Acima do limite de temperatura do engenheiro.
    pub quente: bool,
    /// Acima do limite de desgaste do engenheiro.
    pub gasto: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pneus {
    /// Como se veem de cima: frente esquerda, frente direita, trás esquerda, trás direita.
    pub rodas: [Roda; 4],
    /// Id do composto ("macio", "medio"…; a página põe o nome). `None` = desconhecido.
    pub composto: Option<&'static str>,
    /// Número do composto real na F1 (C0 a C6).
    pub c: Option<u8>,
    /// Voltas deste jogo de pneus.
    pub voltas: Option<u8>,
    /// O conjunto está abaixo do limite de temperatura do engenheiro.
    pub frios: bool,
}

/// Uma mudança de tempo prevista pelo jogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mudanca {
    pub minutos: u8,
    /// Código do tempo do F1 (0 limpo … 5 tempestade).
    pub ceu: u8,
    pub chuva_pct: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Previsao {
    /// As próximas mudanças, por ordem; nenhuma = fica como está até [`Self::ate_min`].
    pub mudancas: [Option<Mudanca>; MAX_MUDANCAS],
    /// Até quantos minutos vai a previsão.
    pub ate_min: u8,
    /// Maior probabilidade de chuva até lá (%).
    pub chuva_max_pct: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Combustivel {
    /// Voltas, em décimas: as que o depósito aguenta ou, com [`Self::margem`], as que sobram
    /// (+) ou faltam (−) no fim da corrida.
    pub voltas_d: Option<i16>,
    /// As voltas são a margem até ao fim da corrida, e não o que há no depósito.
    pub margem: bool,
    /// Massa em décimas de kg.
    pub kg_d: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Bateria {
    /// Parte dos 4 MJ que o regulamento da F1 deixa usar (ver o pipeline).
    pub pct: Option<u8>,
    /// Energia em décimas de MJ.
    pub mj_d: u8,
    /// Modo do ERS: 0 nenhum, 1 médio, 2 volta rápida, 3 boost.
    pub modo: Option<u8>,
}

/// O painel inteiro. O `Default` é o painel vazio (`{}`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Painel {
    pub pneus: Option<Pneus>,
    /// Contrarrelógio: o jogo não conta desgaste nem combustível.
    pub contrarrelogio: bool,
    /// Outro jogo, de que ainda só se leem as condições da pista: a página di-lo.
    pub sem_pneus: bool,
    /// Tempo que faz, no código do F1 (0 limpo … 5 tempestade).
    pub ceu: Option<u8>,
    /// Está a chover (jogos sem o código do F1).
    pub chuva: Option<bool>,
    /// Id do estado da pista ("seca", "humida", "molhada", "muitoMolhada").
    pub piso: Option<&'static str>,
    pub pista_c: Option<i8>,
    pub ar_c: Option<i8>,
    /// Velocidade do vento (km/h). Só nos jogos que a publicam: o F1 25 não a dá.
    pub vento_kmh: Option<u16>,
    pub previsao: Option<Previsao>,
    pub combustivel: Option<Combustivel>,
    pub bateria: Option<Bateria>,
    /// Danos: (id da peça, %); `None` na percentagem = avaria sem medida.
    pub danos: [Option<(&'static str, Option<u8>)>; MAX_DANOS],
}

/// Separa os campos de um objeto JSON com vírgulas.
struct Campos<'a> {
    o: &'a mut String,
    primeiro: bool,
}

impl<'a> Campos<'a> {
    fn novo(o: &'a mut String) -> Self {
        o.push('{');
        Self { o, primeiro: true }
    }
    fn chave(&mut self, k: &str) -> &mut String {
        if !self.primeiro {
            self.o.push(',');
        }
        self.primeiro = false;
        let _ = write!(self.o, "\"{k}\":");
        self.o
    }
    fn inteiro<T: Into<i64>>(&mut self, k: &str, v: Option<T>) {
        if let Some(v) = v {
            let v: i64 = v.into();
            let _ = write!(self.chave(k), "{v}");
        }
    }
    fn sinal(&mut self, k: &str, v: bool) {
        if v {
            self.chave(k).push('1');
        }
    }
    fn id(&mut self, k: &str, v: Option<&str>) {
        if let Some(v) = v {
            text(self.chave(k), v);
        }
    }
    fn decimas<T: Into<f32>>(&mut self, k: &str, v: Option<T>) {
        if let Some(v) = v {
            num(self.chave(k), v.into() / 10.0);
        }
    }
    fn fim(self) {
        self.o.push('}');
    }
}

impl Painel {
    pub fn to_json(&self) -> String {
        let mut o = String::with_capacity(512);
        let mut c = Campos::novo(&mut o);
        if let Some(p) = &self.pneus {
            let mut pn = Campos::novo(c.chave("pneus"));
            let rodas = pn.chave("rodas");
            rodas.push('[');
            for (i, r) in p.rodas.iter().enumerate() {
                if i > 0 {
                    rodas.push(',');
                }
                let mut rd = Campos::novo(rodas);
                rd.inteiro("desg", r.desgaste_pct);
                rd.inteiro("int", r.interior_c);
                rd.inteiro("sup", r.superficie_c);
                rd.decimas("psi", r.pressao_dpsi);
                rd.sinal("quente", r.quente);
                rd.sinal("gasto", r.gasto);
                rd.fim();
            }
            rodas.push(']');
            pn.id("comp", p.composto);
            pn.inteiro("c", p.c);
            pn.inteiro("voltas", p.voltas);
            pn.sinal("frios", p.frios);
            pn.fim();
        }
        c.sinal("cr", self.contrarrelogio);
        c.sinal("semPneus", self.sem_pneus);
        c.inteiro("ceu", self.ceu);
        c.inteiro("chuva", self.chuva.map(u8::from));
        c.id("piso", self.piso);
        c.inteiro("pista", self.pista_c);
        c.inteiro("ar", self.ar_c);
        c.inteiro("vento", self.vento_kmh);
        if let Some(p) = &self.previsao {
            let mut pv = Campos::novo(c.chave("prev"));
            let m = pv.chave("muda");
            m.push('[');
            for (i, x) in p.mudancas.iter().flatten().enumerate() {
                let sep = if i > 0 { "," } else { "" };
                let _ = write!(m, "{sep}[{},{},{}]", x.minutos, x.ceu, x.chuva_pct);
            }
            m.push(']');
            pv.inteiro("ate", Some(p.ate_min));
            pv.inteiro("chuva", Some(p.chuva_max_pct));
            pv.fim();
        }
        if let Some(f) = &self.combustivel {
            let mut cb = Campos::novo(c.chave("comb"));
            cb.decimas("voltas", f.voltas_d);
            cb.sinal("margem", f.margem && f.voltas_d.is_some());
            cb.decimas("kg", f.kg_d);
            cb.fim();
        }
        if let Some(b) = &self.bateria {
            let mut bt = Campos::novo(c.chave("bat"));
            bt.inteiro("pct", b.pct);
            bt.decimas("mj", Some(b.mj_d));
            bt.inteiro("modo", b.modo);
            bt.fim();
        }
        if self.danos.iter().any(Option::is_some) {
            let d = c.chave("danos");
            d.push('[');
            for (i, (id, pct)) in self.danos.iter().flatten().enumerate() {
                d.push_str(if i > 0 { ",[" } else { "[" });
                text(d, id);
                match pct {
                    Some(p) => {
                        let _ = write!(d, ",{p}]");
                    }
                    None => d.push_str(",null]"),
                }
            }
            d.push(']');
        }
        c.fim();
        o
    }
}

/// O último painel publicado e quando o jogo deu sinal pela última vez.
#[derive(Debug)]
pub(crate) struct Publicado {
    versao: u64,
    json: Arc<str>,
    sinal: Option<Instant>,
}

impl Default for Publicado {
    fn default() -> Self {
        Self {
            versao: 0,
            json: Arc::from("{}"),
            sinal: None,
        }
    }
}

impl Publicado {
    pub(crate) fn publicar(&mut self, p: &Painel, agora: Instant) {
        self.versao += 1;
        self.json = Arc::from(p.to_json());
        self.sinal = Some(agora);
    }

    /// O painel continua igual, mas o jogo continua a mandar dados.
    pub(crate) fn vivo(&mut self, agora: Instant) {
        self.sinal = Some(agora);
    }

    /// (versão, JSON) para mandar ao ecrã; a versão 0 é o painel vazio (nada publicado, ou o
    /// jogo deixou de dar sinal).
    pub(crate) fn ler(&self, agora: Instant) -> (u64, Arc<str>) {
        match self.sinal {
            Some(t) if agora.saturating_duration_since(t) < SEM_SINAL => {
                (self.versao, self.json.clone())
            }
            _ => (0, Arc::from("{}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cheio() -> Painel {
        let roda = Roda {
            desgaste_pct: Some(12),
            interior_c: Some(94),
            superficie_c: Some(101),
            pressao_dpsi: Some(234),
            ..Default::default()
        };
        Painel {
            pneus: Some(Pneus {
                rodas: [
                    roda,
                    Roda {
                        interior_c: Some(118),
                        quente: true,
                        gasto: true,
                        ..roda
                    },
                    roda,
                    Roda::default(),
                ],
                composto: Some("medio"),
                c: Some(3),
                voltas: Some(7),
                frios: false,
            }),
            ceu: Some(1),
            pista_c: Some(31),
            ar_c: Some(-2),
            previsao: Some(Previsao {
                mudancas: [
                    Some(Mudanca {
                        minutos: 5,
                        ceu: 3,
                        chuva_pct: 60,
                    }),
                    Some(Mudanca {
                        minutos: 15,
                        ceu: 4,
                        chuva_pct: 90,
                    }),
                    None,
                ],
                ate_min: 30,
                chuva_max_pct: 90,
            }),
            combustivel: Some(Combustivel {
                voltas_d: Some(-4),
                margem: true,
                kg_d: Some(124),
            }),
            bateria: Some(Bateria {
                pct: Some(63),
                mj_d: 25,
                modo: Some(2),
            }),
            danos: [
                Some(("asaEsq", Some(30))),
                Some(("drs", None)),
                None,
                None,
                None,
                None,
            ],
            ..Default::default()
        }
    }

    #[test]
    fn json_is_exact_and_valid() {
        let j = cheio().to_json();
        assert_eq!(
            j,
            "{\"pneus\":{\"rodas\":[{\"desg\":12,\"int\":94,\"sup\":101,\"psi\":23.4},\
             {\"desg\":12,\"int\":118,\"sup\":101,\"psi\":23.4,\"quente\":1,\"gasto\":1},\
             {\"desg\":12,\"int\":94,\"sup\":101,\"psi\":23.4},{}],\
             \"comp\":\"medio\",\"c\":3,\"voltas\":7},\
             \"ceu\":1,\"pista\":31,\"ar\":-2,\
             \"prev\":{\"muda\":[[5,3,60],[15,4,90]],\"ate\":30,\"chuva\":90},\
             \"comb\":{\"voltas\":-0.4,\"margem\":1,\"kg\":12.4},\
             \"bat\":{\"pct\":63,\"mj\":2.5,\"modo\":2},\
             \"danos\":[[\"asaEsq\",30],[\"drs\",null]]}"
        );
        serde_json::from_str::<serde_json::Value>(&j).expect("JSON válido");
    }

    #[test]
    fn what_the_game_does_not_say_is_not_in_the_json() {
        assert_eq!(Painel::default().to_json(), "{}");
        let j = Painel {
            pneus: Some(Pneus::default()),
            contrarrelogio: true,
            ..Default::default()
        }
        .to_json();
        assert_eq!(j, "{\"pneus\":{\"rodas\":[{},{},{},{}]},\"cr\":1}");
        // Outro jogo: só condições.
        let j = Painel {
            sem_pneus: true,
            chuva: Some(false),
            piso: Some("humida"),
            vento_kmh: Some(12),
            ..Default::default()
        }
        .to_json();
        assert_eq!(
            j,
            "{\"semPneus\":1,\"chuva\":0,\"piso\":\"humida\",\"vento\":12}"
        );
    }

    #[test]
    fn goes_empty_when_the_game_stops() {
        let t = Instant::now();
        let mut p = Publicado::default();
        assert_eq!(&*p.ler(t).1, "{}");
        p.publicar(&cheio(), t);
        let (v1, j) = p.ler(t + Duration::from_secs(4));
        assert!(v1 > 0 && j.contains("medio"));
        // Igual, mas o jogo continua a mandar: continua.
        p.vivo(t + Duration::from_secs(4));
        assert_eq!(p.ler(t + Duration::from_secs(8)).0, v1);
        // Parou: vazio, com outra versão (o ecrã recebe-o).
        let (v, j) = p.ler(t + Duration::from_secs(10));
        assert_eq!((v, &*j), (0, "{}"));
        // Voltou com os mesmos valores: o painel volta.
        p.vivo(t + Duration::from_secs(11));
        assert_eq!(p.ler(t + Duration::from_secs(11)).0, v1);
    }
}
