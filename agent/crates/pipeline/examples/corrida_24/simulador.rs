//! Corrida **sintética** de 24 carros, em datagramas do F1 25 (formato 2026), para medir o custo
//! dos extras e para os testes. Nada disto são dados reais: as velocidades, temperaturas e
//! potências saem de fórmulas simples com ruído, só para terem o tamanho e a forma dos do jogo.
//!
//! Cada [`Corrida::passo`] avança um instante do jogo (1/60 s por defeito) e dá os datagramas
//! desse instante, pela ordem dos números dos pacotes, às frequências da especificação da EA.
//!
//! As opções de `janela` em diante servem o teste da corrida inteira (`src/tests/corrida_inteira.rs`)
//! e vêm desligadas: sem elas saem os pacotes de sempre, byte a byte (há um teste que o confirma).

#![allow(dead_code)]

/// Carros nos pacotes do formato 2026.
pub const CARROS: usize = 24;

/// Curvas da pista a fingir: (fração da volta, velocidade no apex em km/h, mudança).
const CURVAS: [(f64, f64, i8); 8] = [
    (0.08, 95.0, 2),
    (0.17, 210.0, 5),
    (0.29, 130.0, 3),
    (0.41, 250.0, 6),
    (0.52, 80.0, 2),
    (0.66, 180.0, 4),
    (0.79, 110.0, 3),
    (0.93, 150.0, 4),
];
const VMAX_KMH: f64 = 325.0;

/// O que o piloto faz mal numa curva.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vicio {
    /// Trava 25 m mais cedo, e corrige logo: perde pouco, e o treinador não chega a falar disso.
    TravaCedo,
    /// Trava tantos metros mais cedo e com menos força, até ao mesmo ponto mais lento.
    TravaAntes(u8),
    /// Fica 35 m a meio gás depois do ponto mais lento.
    AceleraTarde,
    /// Passa 10 % mais devagar.
    Devagar,
}

impl Vicio {
    /// O ritmo a `d` metros do ponto mais lento de uma curva que se faz a `v` m/s, chegando à
    /// velocidade do fim das retas ([`CHEGADA`]).
    pub fn ritmo(self, d: f64, v: f64) -> Option<f64> {
        let trava = (CHEGADA * CHEGADA - v * v) / 90.0;
        match self {
            Vicio::TravaCedo => (-trava - 25.0..-trava).contains(&d).then_some(0.75),
            Vicio::TravaAntes(m) => {
                let dele_m = trava + f64::from(m);
                (-dele_m..0.0).contains(&d).then(|| {
                    let ideal = (v * v - 90.0 * d).min(CHEGADA * CHEGADA);
                    let dele = v * v - (CHEGADA * CHEGADA - v * v) * d / dele_m;
                    (dele / ideal).sqrt()
                })
            }
            Vicio::AceleraTarde => (0.0..35.0)
                .contains(&d)
                .then(|| v / (v * v + 22.0 * d).sqrt()),
            Vicio::Devagar => (-250.0..150.0).contains(&d).then_some(0.9),
        }
    }
}

/// Velocidade (m/s) no fim das retas desta pista a fingir.
const CHEGADA: f64 = 88.8;

/// O que o piloto faz com a bateria. As potências são inventadas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PerfilErs {
    /// Como nos exemplos: gasta-se quase toda na primeira volta e fica nos 5 %, sempre em modo médio.
    #[default]
    DosExemplos,
    /// Gasta o que recupera: passa a meta com perto de três quartos, em modo médio.
    Equilibrado,
    /// Equilibrado, mas a meio desta volta liga o modo de ataque e só o desliga a meio da seguinte.
    ModoEsquecido(u8),
    /// Não chega ao fim de nenhuma reta, e passa sempre a meta vazia.
    Vazia,
}

/// Bateria cheia (J).
const BATERIA_J: f64 = 4.0e6;

#[derive(Debug, Clone)]
pub struct Opcoes {
    pub uid: u64,
    pub pista_m: u16,
    /// `m_sessionType` (15 = corrida, 18 = contrarrelógio…).
    pub tipo_sessao: u8,
    /// `m_formula` (13 = F1 de 2026).
    pub formula: u8,
    pub hz: f64,
    pub voltas: u8,
    pub jogador: usize,
    /// Carros em pista (os outros lugares vêm vazios, como no jogo).
    pub em_pista: usize,
    /// Humanos além do jogador.
    pub humanos: Vec<usize>,
    /// Carros que param na volta dada.
    pub paragens: Vec<(usize, u8)>,
    /// Carros que desistem a meio da volta dada.
    pub desistencias: Vec<(usize, u8)>,
    /// Ritmo de cada carro face ao mais rápido (1 = igual).
    pub ritmo: [f64; CARROS],
    /// O pacote de extras 16 vem (carros de 2026).
    pub pacote_16: bool,
    /// Janela de paragem do jogo: (volta ideal, última volta). A zeros, o jogo não dá nenhuma.
    pub janela: (u8, u8),
    /// Curvas onde o piloto erra (a primeira é a 1): em 3 de cada 4 voltas, e nunca na volta 2, que
    /// fica como referência.
    pub vicios: Vec<(u8, Vicio)>,
    /// Erros soltos, que não se repetem: a volta, a curva e o que ele lá faz mal.
    pub soltos: Vec<(u8, u8, Vicio)>,
    pub ers: PerfilErs,
    /// Voltas em que o piloto tem Overtake, dos 30 % da volta até à meta. Vazio: como nos exemplos,
    /// sempre disponível, e ativo a fundo.
    pub overtake_nas_voltas: Vec<u8>,
    /// Combustível do piloto à partida e o que ele gasta por volta (kg). A zero: como nos exemplos.
    pub combustivel_kg: f32,
    pub gasto_kg: f32,
    /// Desgaste por volta (%) de cada pneu do piloto, pela ordem do jogo (os de trás primeiro). A
    /// zeros: como nos exemplos.
    pub desgaste: [f32; 4],
    /// Há sempre um carro a estes segundos à frente do piloto e outro a estes segundos atrás (os dois
    /// lugares a seguir ao dele), que fazem o que ele fizer. A zero: cada um anda por si.
    pub transito: f32,
    /// Safety Car: do meio da primeira destas voltas ao meio da segunda, todos a pouco mais de metade
    /// da velocidade.
    pub safety_car: (u8, u8),
    /// Também o que os exemplos deixam por dizer: para onde está virado cada carro, o tempo para o
    /// da frente e o volante a seguir as curvas. Desligado, as direções vão a zeros (parece que estão
    /// todos ao lado do piloto), as distâncias também, e o volante só treme. E o piloto deixa de
    /// fazer voltas iguais ao milésimo: o agente lê isso como um tempo que o jogo ainda não deu.
    pub completo: bool,
}

impl Default for Opcoes {
    fn default() -> Self {
        let mut ritmo = [1.0; CARROS];
        for (i, r) in ritmo.iter_mut().enumerate() {
            // O jogador (0) no meio do pelotão; o último é dobrado cedo.
            *r = 1.0 - 0.0012 * ((i + 12) % CARROS) as f64;
        }
        ritmo[21] = 0.90;
        Self {
            uid: 42,
            pista_m: 5_000,
            tipo_sessao: 15,
            formula: 13,
            hz: 60.0,
            voltas: 5,
            jogador: 0,
            em_pista: 22,
            humanos: vec![3, 7],
            paragens: vec![(0, 3), (5, 2), (9, 4)],
            desistencias: vec![(17, 2)],
            ritmo,
            pacote_16: true,
            janela: (0, 0),
            vicios: Vec::new(),
            soltos: Vec::new(),
            ers: PerfilErs::default(),
            overtake_nas_voltas: Vec::new(),
            combustivel_kg: 0.0,
            gasto_kg: 0.0,
            desgaste: [0.0; 4],
            transito: 0.0,
            safety_car: (0, 0),
            completo: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct VoltaFeita {
    ms: u32,
    s: [u32; 3],
}

#[derive(Debug, Clone)]
struct Carro {
    /// Metros desde a meta da volta 1 (negativo na grelha).
    total: f64,
    v: f64,
    volta: u8,
    inicio_volta: f64,
    ultima_ms: u32,
    setores: [u32; 3],
    feitas: Vec<VoltaFeita>,
    /// Voltas em que cada jogo de pneus acabou.
    trocas: Vec<u8>,
    paragens: u8,
    idade: u8,
    parado_ate: Option<f64>,
    nas_boxes: bool,
    estado: u8,
    acelerador: f64,
    travao: f64,
    ers_j: f64,
    /// Só com [`Opcoes::ers`]: modo, potência elétrica (W) e o que gastou e recuperou nesta volta (J).
    ers_modo: u8,
    ers_w: f64,
    ers_gasto_j: f64,
    ers_recuperado_j: f64,
    combustivel: f64,
    desgaste: f64,
    /// Metros com estes pneus.
    com_pneus_m: f64,
    temp_pneu: f64,
    temp_travao: f64,
}

#[derive(Debug, Clone)]
pub struct Corrida {
    pub o: Opcoes,
    /// Tempo da sessão (s).
    pub t: f64,
    pub frame: u32,
    /// Não volta atrás com um flashback.
    pub frame_geral: u32,
    carros: Vec<Carro>,
    posicoes: [u8; CARROS],
    /// Posição de cada carro no início de cada volta.
    por_volta: Vec<[u8; CARROS]>,
    semente: u32,
    historico: usize,
    /// Segundos da meta até cada [`PASSO_RELOGIO_M`] da volta, ao ritmo do mais rápido.
    relogio: Vec<f64>,
}

/// Onde estão, no pacote da sessão, o Safety Car e a janela de paragem (a volta ideal e a última).
const SAFETY_CAR: usize = 153;
const JANELA: usize = 682;

/// Quando se apagam os semáforos (s de sessão).
const PARTIDA_S: f64 = 5.0;
/// De quantos em quantos metros se mede o tempo ideal da volta.
const PASSO_RELOGIO_M: f64 = 5.0;

struct Bytes(Vec<u8>);
impl Bytes {
    fn u8(&mut self, v: u8) -> &mut Self {
        self.0.push(v);
        self
    }
    fn u16(&mut self, v: u16) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn i16(&mut self, v: i16) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn f32(&mut self, v: f64) -> &mut Self {
        self.0.extend((v as f32).to_le_bytes());
        self
    }
    fn zeros(&mut self, n: usize) -> &mut Self {
        self.0.extend(std::iter::repeat_n(0u8, n));
        self
    }
    fn min_ms(&mut self, ms: u32) -> &mut Self {
        self.u16((ms % 60_000) as u16).u8((ms / 60_000) as u8)
    }
}

/// Velocidade (km/h) e mudança "ideais" num ponto da volta.
fn perfil(fracao: f64, pista_m: f64) -> (f64, i8, bool) {
    let mut v = VMAX_KMH / 3.6;
    let (mut mudanca, mut travar) = (8i8, false);
    for &(apex, vmin, g) in &CURVAS {
        let vm = vmin / 3.6;
        let d = (fracao - apex) * pista_m;
        // Antes do apex trava-se (45 m/s²); depois acelera-se (11 m/s²). A volta fecha sobre si.
        for desvio in [d, d - pista_m, d + pista_m] {
            let lim = if desvio <= 0.0 {
                (vm * vm + 2.0 * 45.0 * -desvio).sqrt()
            } else {
                (vm * vm + 2.0 * 11.0 * desvio).sqrt()
            };
            if lim < v {
                v = lim;
                travar = desvio <= 0.0;
                mudanca = g.max(((v * 3.6 / 40.0) as i8).clamp(1, 8));
            }
        }
    }
    (v * 3.6, mudanca, travar)
}

/// O volante (-1 a 1) num ponto da volta: roda-se até 60 m antes e depois do ponto mais lento, mais
/// nas curvas lentas. Sempre para a direita, para onde dá a volta a pista de [`Corrida::movimento`].
fn volante(na_volta: f64, pista_m: f64) -> f64 {
    let curva = |&(apex, vmin, _): &(f64, f64, i8)| {
        let d = na_volta - apex * pista_m;
        let perto = (d.abs() / 60.0).min(1.0);
        0.7 * (80.0 / vmin) * (perto * std::f64::consts::FRAC_PI_2).cos()
    };
    CURVAS.iter().map(curva).fold(0.0, f64::max)
}

impl Carro {
    /// Um instante da bateria do piloto, com `voltas` voltas começadas (e a parte da de agora).
    fn bateria(&mut self, perfil: PerfilErs, voltas: f64, dt: f64) {
        let ataque = matches!(perfil, PerfilErs::ModoEsquecido(n)
            if (f64::from(n) + 0.5..f64::from(n) + 1.5).contains(&voltas));
        let (gasta_w, recupera_w) = match perfil {
            _ if ataque => (350e3, 350e3),
            PerfilErs::Vazia => (350e3, 100e3),
            // Gasta menos quanto menos tem.
            _ => (60e3 * self.ers_j / BATERIA_J, 350e3),
        };
        let gasta = (gasta_w * self.acelerador * dt).min(self.ers_j);
        let recupera = (recupera_w * self.travao * dt).min(BATERIA_J - self.ers_j);
        self.ers_j += recupera - gasta;
        self.ers_w = (gasta - recupera) / dt;
        self.ers_gasto_j += gasta;
        self.ers_recuperado_j += recupera;
        self.ers_modo = if ataque { 3 } else { 1 };
    }
}

impl Corrida {
    pub fn nova(o: Opcoes) -> Self {
        let carros = (0..CARROS)
            .map(|i| Carro {
                total: -10.0 - 8.0 * i as f64,
                v: 0.0,
                volta: 1,
                inicio_volta: PARTIDA_S,
                ultima_ms: 0,
                setores: [0; 3],
                feitas: Vec::new(),
                trocas: Vec::new(),
                paragens: 0,
                idade: 0,
                parado_ate: None,
                nas_boxes: false,
                estado: if i < o.em_pista { 2 } else { 0 },
                acelerador: 0.0,
                travao: 0.0,
                ers_j: 4.0e6,
                ers_modo: 1,
                ers_w: 0.0,
                ers_gasto_j: 0.0,
                ers_recuperado_j: 0.0,
                combustivel: 100.0,
                desgaste: 0.0,
                com_pneus_m: 0.0,
                temp_pneu: 80.0,
                temp_travao: 300.0,
            })
            .collect();
        let pista = f64::from(o.pista_m);
        let mut relogio = vec![0.0];
        for k in 0..(pista / PASSO_RELOGIO_M).ceil() as usize {
            let meio = (k as f64 + 0.5) * PASSO_RELOGIO_M / pista;
            relogio.push(relogio[k] + PASSO_RELOGIO_M * 3.6 / perfil(meio, pista).0);
        }
        let mut c = Self {
            o,
            t: 0.0,
            frame: 0,
            frame_geral: 0,
            carros,
            posicoes: [0; CARROS],
            por_volta: Vec::new(),
            semente: 12_345,
            historico: 0,
            relogio,
        };
        let eu = c.o.jogador;
        if c.o.combustivel_kg > 0.0 {
            c.carros[eu].combustivel = f64::from(c.o.combustivel_kg);
        }
        match c.o.ers {
            PerfilErs::DosExemplos => {}
            PerfilErs::Vazia => c.carros[eu].ers_j = 0.1 * BATERIA_J,
            _ => c.carros[eu].ers_j = 0.5 * BATERIA_J,
        }
        for i in 0..CARROS {
            if let Some(s) = c.colado(i) {
                c.carros[i].total = c.daqui_a(c.carros[eu].total, s);
            }
        }
        c.ordenar();
        c.por_volta.push(c.posicoes);
        c
    }

    fn acaso(&mut self) -> f64 {
        self.semente = self
            .semente
            .wrapping_mul(1_103_515_245)
            .wrapping_add(12_345);
        f64::from((self.semente >> 16) & 0x7fff) / 32_767.0 - 0.5
    }

    fn ordenar(&mut self) {
        let mut ordem: Vec<usize> = (0..self.o.em_pista).collect();
        ordem.sort_by(|&a, &b| {
            let chave = |i: usize| (self.carros[i].estado != 7, self.carros[i].total);
            chave(b).partial_cmp(&chave(a)).expect("números finitos")
        });
        for (p, &i) in ordem.iter().enumerate() {
            self.posicoes[i] = p as u8 + 1;
        }
    }

    /// Volta e distância na volta de um carro.
    pub fn onde(&self, i: usize) -> (u8, f64) {
        let c = &self.carros[i];
        (
            c.volta,
            c.total - f64::from(c.volta - 1) * f64::from(self.o.pista_m),
        )
    }

    pub fn posicao(&self, i: usize) -> u8 {
        self.posicoes[i]
    }

    /// Tempo (ms) e setores das voltas acabadas de um carro.
    pub fn tempos(&self, i: usize) -> Vec<(u32, [u32; 3])> {
        self.carros[i].feitas.iter().map(|f| (f.ms, f.s)).collect()
    }

    /// Metros até ao ponto mais lento da curva que vem a seguir ao carro `i`.
    pub fn ate_a_curva(&self, i: usize) -> f64 {
        let (d, pista) = (self.onde(i).1, f64::from(self.o.pista_m));
        let falta = CURVAS.iter().map(|c| (c.0 * pista - d).rem_euclid(pista));
        falta.fold(pista, f64::min)
    }

    /// O Safety Car está em pista?
    pub fn neutralizada(&self) -> bool {
        let (sai, recolhe) = self.o.safety_car;
        let (volta, d) = self.onde(self.o.jogador);
        let agora = f64::from(volta) + d / f64::from(self.o.pista_m);
        sai > 0 && (f64::from(sai) + 0.5..f64::from(recolhe) + 0.5).contains(&agora)
    }

    /// O tempo (s) da meta da volta 1 até aqui, ao ritmo do mais rápido.
    fn instante(&self, total: f64) -> f64 {
        let pista = f64::from(self.o.pista_m);
        let voltas = (total / pista).floor();
        voltas * self.na_volta_s(pista) + self.na_volta_s(total - voltas * pista)
    }

    fn na_volta_s(&self, d: f64) -> f64 {
        let k = d / PASSO_RELOGIO_M;
        let i = (k as usize).min(self.relogio.len() - 2);
        let (a, b) = (self.relogio[i], self.relogio[i + 1]);
        a + (b - a) * (k - i as f64)
    }

    /// Onde se está `s` segundos depois de passar aqui (antes, se for negativo), a esse ritmo.
    fn daqui_a(&self, total: f64, s: f64) -> f64 {
        let pista = f64::from(self.o.pista_m);
        let volta_s = self.na_volta_s(pista);
        let t = self.instante(total) + s;
        let voltas = (t / volta_s).floor();
        let t = t - voltas * volta_s;
        let i = self.relogio.partition_point(|&x| x <= t).max(1) - 1;
        let i = i.min(self.relogio.len() - 2);
        let (a, b) = (self.relogio[i], self.relogio[i + 1]);
        voltas * pista + ((i as f64 + (t - a) / (b - a)) * PASSO_RELOGIO_M).min(pista)
    }

    /// Com [`Opcoes::transito`], a quantos segundos do piloto anda sempre o carro `i` (negativo:
    /// atrás dele).
    fn colado(&self, i: usize) -> Option<f64> {
        let n = self.o.em_pista;
        if self.o.transito <= 0.0 || i >= n {
            return None;
        }
        let s = f64::from(self.o.transito) * self.o.ritmo[self.o.jogador];
        match (i + n - self.o.jogador) % n {
            1 => Some(s),
            2 => Some(-s),
            _ => None,
        }
    }

    /// Quanto o piloto abranda por errar, a `d` metros da volta `volta` ([`Opcoes::vicios`]).
    fn erro(&self, volta: u8, d: f64) -> f64 {
        let erros = self.o.vicios.iter().enumerate();
        // Cada vício descansa numa volta diferente das quatro.
        let erros = erros.filter(|(k, _)| volta != 2 && (usize::from(volta) + k) % 4 < 3);
        let soltos = self.o.soltos.iter().filter(|e| e.0 == volta);
        soltos
            .map(|e| (e.1, e.2))
            .chain(erros.map(|(_, e)| *e))
            .find_map(|(curva, vicio)| {
                let (apex, vmin, _) = CURVAS[usize::from(curva) - 1];
                vicio.ritmo(d - apex * f64::from(self.o.pista_m), vmin / 3.6)
            })
            .unwrap_or(1.0)
    }

    /// O tempo (ms) que o carro da frente leva de avanço ao carro `i`; 0 se não há.
    fn para_o_da_frente(&self, i: usize) -> u32 {
        let lugar = self.posicoes[i].wrapping_sub(1);
        let da_frente = (0..self.o.em_pista).find(|&k| lugar > 0 && self.posicoes[k] == lugar);
        da_frente.map_or(0, |k| {
            let s = self.instante(self.carros[k].total) - self.instante(self.carros[i].total);
            (s / self.o.ritmo[i] * 1_000.0) as u32
        })
    }

    pub fn acabou(&self) -> bool {
        self.carros[self.o.jogador].volta > self.o.voltas
    }

    /// Volta a um instante guardado antes (flashback): tudo como estava, só o contador geral
    /// de instantes continua para a frente, como no jogo.
    pub fn voltar_a(&mut self, antes: &Corrida) {
        let geral = self.frame_geral;
        let semente = self.semente;
        *self = antes.clone();
        self.frame_geral = geral;
        // O que se conduz depois não é igual ao que se desfez.
        self.semente = semente;
    }

    /// O que acontece em `dt` segundos, sem mandar nada.
    pub fn avancar(&mut self, dt: f64) {
        self.t += dt;
        self.frame += 1;
        self.frame_geral += 1;
        if self.t < PARTIDA_S {
            return;
        }
        let pista = f64::from(self.o.pista_m);
        let (eu, neutra) = (self.o.jogador, self.neutralizada());
        for i in 0..self.o.em_pista {
            let ruido = self.acaso();
            let (t, mut ritmo) = (self.t, self.o.ritmo[i]);
            if i == eu && !(self.o.vicios.is_empty() && self.o.soltos.is_empty()) {
                let (volta, d) = self.onde(i);
                ritmo *= self.erro(volta, d);
            }
            if i == eu && self.o.completo {
                // Umas décimas de volta para volta; a 2, a da referência, é das melhores.
                ritmo *= 1.0 - 0.001 * f64::from((self.onde(i).0 + 3) % 5 * 2 % 5);
            }
            if neutra {
                ritmo *= 0.55;
            }
            // Quem anda colado ao piloto está onde ele esteve, ou vai estar, e vai com ele às boxes.
            let colado = self.colado(i).map(|s| {
                let la = self.daqui_a(self.carros[eu].total, s);
                ((la - self.carros[i].total) / dt, self.carros[eu].nas_boxes)
            });
            let para = self
                .o
                .paragens
                .iter()
                .any(|&(k, n)| k == i && n == self.carros[i].volta);
            let desiste = self
                .o
                .desistencias
                .iter()
                .any(|&(k, n)| k == i && n == self.carros[i].volta);
            let c = &mut self.carros[i];
            if c.estado != 2 {
                c.v = 0.0;
                continue;
            }
            let na_volta = c.total - f64::from(c.volta - 1) * pista;
            let f = (na_volta / pista).rem_euclid(1.0);
            if desiste && f > 0.5 {
                c.estado = 7;
                continue;
            }
            let (ideal, _, _) = perfil(f, pista);
            let mut alvo = ideal * ritmo / 3.6;
            // Via das boxes: do 96 % da volta até aos 200 m da seguinte, a 80 km/h, com 2,5 s
            // parado logo depois da meta.
            c.nas_boxes = (para && f > 0.96) || (c.nas_boxes && na_volta < 200.0);
            if c.nas_boxes {
                alvo = alvo.min(80.0 / 3.6);
                if na_volta > 50.0 && na_volta < 60.0 && c.parado_ate.is_none() {
                    c.parado_ate = Some(t + 2.5);
                    c.paragens += 1;
                    c.trocas.push(c.volta - 1);
                    c.idade = 0;
                    c.desgaste = 0.0;
                    c.com_pneus_m = 0.0;
                }
                if c.parado_ate.is_some_and(|x| t < x) {
                    alvo = 0.0;
                }
            } else {
                c.parado_ate = None;
            }
            let antes = c.v;
            c.v = if alvo > c.v {
                (c.v + 14.0 * dt).min(alvo)
            } else {
                (c.v - 48.0 * dt).max(alvo)
            } * (1.0 + 0.0006 * ruido);
            if let Some((v, nas_boxes)) = colado {
                (c.v, c.nas_boxes) = (v.max(0.0), nas_boxes);
            }
            let a = (c.v - antes) / dt;
            c.acelerador = if a > -2.0 {
                (0.55 + a / 20.0 + 0.02 * ruido).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if c.v > 88.0 {
                c.acelerador = 1.0;
            }
            c.travao = if a < -8.0 {
                (-a / 48.0 + 0.02 * ruido).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if i == eu && self.o.ers != PerfilErs::DosExemplos {
                c.bateria(self.o.ers, f64::from(c.volta) + f, dt);
            } else {
                c.ers_j = (c.ers_j - 120_000.0 * c.acelerador * dt + 250_000.0 * c.travao * dt)
                    .clamp(200_000.0, BATERIA_J);
            }
            let (gasto_kg, por_m) = if i == eu && self.o.gasto_kg > 0.0 {
                (f64::from(self.o.gasto_kg), pista)
            } else {
                (1.6, 5_000.0)
            };
            c.combustivel = (c.combustivel - gasto_kg * c.v * dt / por_m).max(0.1);
            c.desgaste += 1.4 * c.v * dt / 5_000.0;
            c.temp_pneu += (92.0 + 10.0 * c.travao - c.temp_pneu) * dt * 0.2;
            c.temp_travao += (300.0 + 700.0 * c.travao - c.temp_travao) * dt * 1.5;
            let passo = c.v * dt;
            c.total += passo;
            c.com_pneus_m += passo;
            let na_volta = c.total - f64::from(c.volta - 1) * pista;
            let agora_ms = ((t - c.inicio_volta) * 1000.0) as u32;
            if c.setores[0] == 0 && na_volta >= pista * 0.31 {
                c.setores[0] = agora_ms;
            }
            if c.setores[1] == 0 && na_volta >= pista * 0.68 {
                c.setores[1] = agora_ms - c.setores[0];
            }
            if na_volta >= pista {
                // O instante exato da meta, entre os dois passos.
                let fim = t - (na_volta - pista) / c.v.max(1.0);
                let ms = ((fim - c.inicio_volta) * 1000.0).round() as u32;
                let s = [c.setores[0], c.setores[1], ms - c.setores[0] - c.setores[1]];
                c.feitas.push(VoltaFeita { ms, s });
                c.ultima_ms = ms;
                c.setores = [0; 3];
                (c.ers_gasto_j, c.ers_recuperado_j) = (0.0, 0.0);
                c.inicio_volta = fim;
                c.volta += 1;
                c.idade += 1;
                if c.volta > self.o.voltas {
                    c.estado = 3;
                }
            }
        }
        self.ordenar();
        let lider = (0..self.o.em_pista)
            .map(|i| self.carros[i].volta)
            .max()
            .unwrap_or(1);
        while self.por_volta.len() < usize::from(lider) {
            self.por_volta.push([0; CARROS]);
        }
        for (i, &p) in self.posicoes.iter().enumerate().take(self.o.em_pista) {
            let linha = &mut self.por_volta[usize::from(self.carros[i].volta) - 1];
            if linha[i] == 0 {
                linha[i] = p;
            }
        }
    }

    fn cabecalho(&self, id: u8) -> Bytes {
        let mut b = Bytes(Vec::with_capacity(1500));
        b.u16(2026).u8(25).u8(1).u8(20).u8(1).u8(id);
        b.0.extend(self.o.uid.to_le_bytes());
        b.f32(self.t)
            .u32(self.frame)
            .u32(self.frame_geral)
            .u8(self.o.jogador as u8)
            .u8(255);
        b
    }

    /// Avança um instante e junta a `saida` os datagramas dele.
    pub fn passo(&mut self, saida: &mut Vec<Vec<u8>>) {
        let dt = 1.0 / self.o.hz;
        self.avancar(dt);
        let cada = |hz: f64| {
            self.frame
                .is_multiple_of(((self.o.hz / hz).round() as u32).max(1))
        };
        let (h2, h1, h20, h10, h02) = (cada(2.0), cada(1.0), cada(20.0), cada(10.0), cada(0.2));
        saida.push(self.movimento());
        if h2 || self.frame == 1 {
            saida.push(self.sessao());
        }
        saida.push(self.voltas());
        if h02 || self.frame == 1 {
            saida.push(self.participantes());
        }
        saida.push(self.telemetria());
        saida.push(self.estado());
        if h10 {
            saida.push(self.danos());
        }
        if h20 {
            let i = self.historico % self.o.em_pista.max(1);
            self.historico += 1;
            saida.push(self.historia(i));
        }
        if h1 {
            saida.push(self.posicoes_por_volta(0));
        }
        if self.o.pacote_16 {
            saida.push(self.telemetria_2());
        }
    }

    pub fn movimento(&mut self) -> Vec<u8> {
        let mut b = self.cabecalho(0);
        for i in 0..CARROS {
            let r = self.acaso();
            let c = &self.carros[i];
            let ang = std::f64::consts::TAU * (c.total / f64::from(self.o.pista_m)).rem_euclid(1.0);
            let (x, z) = (800.0 * ang.cos(), 500.0 * ang.sin());
            b.f32(x).f32(0.0).f32(z);
            if self.o.completo {
                // A tangente da elipse, no sentido em que se anda, e a direita dela.
                let (fx, fz) = (-800.0 * ang.sin(), 500.0 * ang.cos());
                let n = fx.hypot(fz);
                let (fx, fz) = (fx / n, fz / n);
                b.f32(fx * c.v).f32(0.0).f32(fz * c.v);
                for eixo in [fx, 0.0, fz, -fz, 0.0, fx] {
                    b.i16((eixo * 32_767.0) as i16);
                }
            } else {
                b.f32(-ang.sin() * c.v).f32(0.0).f32(ang.cos() * c.v);
                b.zeros(12);
            }
            let lateral = (c.v / 20.0).powi(2) * (3.0 * ang).sin() * 0.2 + 0.05 * r;
            b.i16((lateral * 1000.0) as i16);
            b.i16(((c.acelerador - 4.0 * c.travao) * 1000.0 + 30.0 * r) as i16);
            b.i16(1000);
            b.zeros(12);
        }
        b.0
    }

    pub fn sessao(&self) -> Vec<u8> {
        let mut b = self.cabecalho(1);
        b.u8(0).u8(31).u8(24).u8(self.o.voltas).u16(self.o.pista_m);
        b.u8(self.o.tipo_sessao).u8(200).u8(self.o.formula);
        let n = 926 - b.0.len();
        b.zeros(n);
        b.0[SAFETY_CAR] = self.neutralizada().into();
        (b.0[JANELA], b.0[JANELA + 1]) = self.o.janela;
        b.0
    }

    pub fn voltas(&self) -> Vec<u8> {
        let mut b = self.cabecalho(2);
        for i in 0..CARROS {
            let c = &self.carros[i];
            if i >= self.o.em_pista {
                b.zeros(57);
                continue;
            }
            let na_volta = c.total - f64::from(c.volta - 1) * f64::from(self.o.pista_m);
            let agora = ((self.t - c.inicio_volta).max(0.0) * 1000.0) as u32;
            b.u32(c.ultima_ms).u32(agora);
            b.min_ms(c.setores[0]).min_ms(c.setores[1]);
            if self.o.completo {
                b.min_ms(self.para_o_da_frente(i)).zeros(3);
            } else {
                b.zeros(6);
            }
            b.f32(na_volta).f32(c.total).f32(0.0);
            b.u8(self.posicoes[i])
                .u8(c.volta)
                .u8(u8::from(c.nas_boxes) * 2)
                .u8(c.paragens);
            b.u8(if c.setores[0] == 0 {
                0
            } else if c.setores[1] == 0 {
                1
            } else {
                2
            });
            b.u8(0).u8(0).u8(0).u8(0).u8(0).u8(0).u8(i as u8 + 1);
            b.u8(4).u8(c.estado).u8(u8::from(c.nas_boxes));
            b.u16(0).u16(0).u8(0).f32(320.0).u8(255);
        }
        b.u8(255).u8(255);
        b.0
    }

    /// O nome é de propósito um texto que nenhum teste pode encontrar no que a app grava.
    pub fn participantes(&self) -> Vec<u8> {
        let mut b = self.cabecalho(4);
        b.u8(self.o.em_pista as u8);
        for i in 0..CARROS {
            if i >= self.o.em_pista {
                b.u8(0).u16(65_535).u16(0).u16(65_535);
                b.zeros(53);
                continue;
            }
            let humano = i == self.o.jogador || self.o.humanos.contains(&i);
            b.u8(u8::from(!humano));
            b.u16(if humano { 65_535 } else { 100 + i as u16 });
            b.u16(if humano { 40_000 + i as u16 } else { 0 });
            b.u16(476 + (i as u16 / 2)).u8(0).u8(60 + i as u8).u8(77);
            let mut nome = [0u8; 32];
            nome[..14].copy_from_slice(b"NOME-A-FINGIR-");
            nome[14] = b'A' + i as u8;
            b.0.extend(nome);
            b.u8(0).u8(1).u16(0).u8(1).u8(0).zeros(12);
        }
        b.0
    }

    pub fn telemetria(&mut self) -> Vec<u8> {
        let mut b = self.cabecalho(6);
        for i in 0..CARROS {
            let r = self.acaso();
            let c = &self.carros[i];
            let kmh = c.v * 3.6;
            let f = (c.total / f64::from(self.o.pista_m)).rem_euclid(1.0);
            let g = if kmh < 2.0 {
                0
            } else {
                perfil(f, f64::from(self.o.pista_m)).1
            };
            let rpm = if i >= self.o.em_pista {
                0.0
            } else {
                (4_000.0 + 9_000.0 * (kmh / (f64::from(g.max(1)) * 42.0)).min(1.0)) + 40.0 * r
            };
            let roda = if self.o.completo {
                volante(self.onde(i).1, f64::from(self.o.pista_m)) + 0.02 * r
            } else {
                0.1 * r
            };
            b.u16(kmh as u16).f32(c.acelerador).f32(roda).f32(c.travao);
            b.u8(0).u8(g as u8).u16(rpm as u16).u8(0);
            b.u8(60).u16(0x3fff);
            for k in 0..4 {
                b.u16((c.temp_travao + 12.0 * f64::from(k) + 2.0 * r) as u16);
            }
            for k in 0..4 {
                b.u8((c.temp_pneu + 4.0 * r + f64::from(k)) as u8);
            }
            for k in 0..4 {
                b.u8((c.temp_pneu + 5.0 + f64::from(k)) as u8);
            }
            b.u8((105.0 + 6.0 * c.acelerador) as u8);
            for k in 0..4 {
                b.f32(22.0 + 0.03 * (c.temp_pneu - 90.0) + 0.4 * f64::from(k / 2) + 0.01 * r);
            }
            b.zeros(4);
        }
        b.u8(255).u8(255).u8(0);
        b.0
    }

    pub fn estado(&self) -> Vec<u8> {
        let mut b = self.cabecalho(7);
        for i in 0..CARROS {
            let c = &self.carros[i];
            if i >= self.o.em_pista {
                b.zeros(59);
                continue;
            }
            // Os outros humanos têm "Your Telemetry: Restricted": campos a zero, como no jogo.
            let ve = f64::from(u8::from(!self.o.humanos.contains(&i)));
            b.u8(0).u8(0).u8(1).u8(56).u8(u8::from(c.nas_boxes));
            b.f32(c.combustivel * ve).f32(110.0 * ve).f32(1.5 * ve);
            b.u16(13_000).u16(4_000).u8(8).u8(0).u16(0);
            let composto = if c.paragens == 0 { (18, 17) } else { (19, 18) };
            b.u8(composto.0).u8(composto.1).u8(c.idade).u8(0);
            b.f32(ve * (70_000.0 + 340_000.0 * c.acelerador));
            if i == self.o.jogador && self.o.ers != PerfilErs::DosExemplos {
                b.f32(c.ers_w).f32(c.ers_j).u8(c.ers_modo);
                b.f32(c.ers_recuperado_j)
                    .f32(0.0)
                    .f32(8.5e6)
                    .f32(c.ers_gasto_j);
                b.u8(0);
                continue;
            }
            b.f32(ve * (120_000.0 * c.acelerador - 100_000.0 * c.travao));
            b.f32(ve * c.ers_j).u8(if ve > 0.0 { 1 } else { 0 });
            let gasto = (self.t - c.inicio_volta).max(0.0) * 30_000.0;
            b.f32(ve * gasto * 0.8)
                .f32(0.0)
                .f32(ve * 8.5e6)
                .f32(ve * gasto);
            b.u8(0);
        }
        b.0
    }

    pub fn danos(&self) -> Vec<u8> {
        let mut b = self.cabecalho(10);
        for i in 0..CARROS {
            let c = &self.carros[i];
            if i >= self.o.em_pista || self.o.humanos.contains(&i) {
                b.zeros(46);
                continue;
            }
            if i == self.o.jogador && self.o.desgaste != [0.0; 4] {
                let voltas = c.com_pneus_m / f64::from(self.o.pista_m);
                for por_volta in self.o.desgaste {
                    b.f32((f64::from(por_volta) * voltas).min(100.0));
                }
            } else {
                for k in 0..4 {
                    b.f32(c.desgaste * (1.0 + 0.05 * f64::from(k)));
                }
            }
            b.zeros(12);
            b.zeros(8).u8(2).u8(1);
            b.u8(8).u8(5).u8(6).u8(12).u8(7).u8(9);
            b.zeros(2);
        }
        b.0
    }

    pub fn historia(&self, i: usize) -> Vec<u8> {
        let c = &self.carros[i];
        let mut b = self.cabecalho(11);
        let a_meio = usize::from(c.estado == 2);
        let n = (c.feitas.len() + a_meio).min(100);
        b.u8(i as u8).u8(n as u8).u8(c.trocas.len() as u8 + 1);
        b.zeros(4);
        for k in 0..100 {
            match c.feitas.get(k) {
                Some(f) => {
                    b.u32(f.ms).min_ms(f.s[0]).min_ms(f.s[1]).min_ms(f.s[2]);
                    b.u8(15);
                }
                None if k + 1 == n => {
                    b.u32(0).min_ms(c.setores[0]).min_ms(c.setores[1]).min_ms(0);
                    b.u8(15);
                }
                None => {
                    b.zeros(14);
                }
            }
        }
        for k in 0..8 {
            if k < c.trocas.len() {
                b.u8(c.trocas[k]);
            } else if k == c.trocas.len() {
                b.u8(255);
            } else {
                b.zeros(3);
                continue;
            }
            let composto = if k == 0 { (18, 17) } else { (19, 18) };
            b.u8(composto.0).u8(composto.1);
        }
        b.0
    }

    pub fn posicoes_por_volta(&self, desde: usize) -> Vec<u8> {
        let mut b = self.cabecalho(15);
        let n = self.por_volta.len().saturating_sub(desde).min(50);
        b.u8(n as u8).u8(desde as u8);
        for k in 0..50 {
            match self.por_volta.get(desde + k) {
                Some(l) if k < n => b.0.extend(l),
                _ => {
                    b.zeros(CARROS);
                }
            }
        }
        b.0
    }

    pub fn telemetria_2(&self) -> Vec<u8> {
        let mut b = self.cabecalho(16);
        for i in 0..CARROS {
            let c = &self.carros[i];
            if i >= self.o.em_pista {
                b.zeros(10);
                continue;
            }
            b.u8(u8::from(c.v > 70.0)).u8(1).u16(0);
            let (disponivel, ativo) = if self.o.overtake_nas_voltas.is_empty() {
                (true, c.v > 80.0)
            } else {
                let (volta, d) = self.onde(i);
                let nesta = self.o.overtake_nas_voltas.contains(&volta);
                let aberto = d > 0.3 * f64::from(self.o.pista_m);
                (i == self.o.jogador && nesta && aberto, false)
            };
            b.u8(disponivel.into()).u8(ativo.into()).u16(0).u8(1).u8(0);
        }
        b.0
    }

    pub fn classificacao(&self) -> Vec<u8> {
        let mut b = self.cabecalho(8);
        b.u8(self.o.em_pista as u8);
        for i in 0..CARROS {
            let c = &self.carros[i];
            if i >= self.o.em_pista {
                b.zeros(46);
                continue;
            }
            b.u8(self.posicoes[i])
                .u8(c.feitas.len() as u8)
                .u8(i as u8 + 1)
                .u8(0)
                .u8(c.paragens)
                .u8(if c.estado == 2 { 3 } else { c.estado })
                .u8(2);
            b.u32(c.feitas.iter().map(|f| f.ms).min().unwrap_or(0));
            b.0.extend(self.t.to_le_bytes());
            b.u8(0).u8(0).u8(c.trocas.len() as u8 + 1).zeros(24);
        }
        b.0
    }

    /// Um evento sem dados ("SSTA", "SEND", "LGOT"…).
    pub fn evento(&self, codigo: &[u8; 4]) -> Vec<u8> {
        let mut b = self.cabecalho(3);
        b.0.extend(codigo);
        b.zeros(12);
        b.0
    }
}
