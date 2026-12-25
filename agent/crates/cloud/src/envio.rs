//! Quando enviar a fila das voltas: logo que chega uma volta, sem martelar o servidor.
//!
//! - Uma volta acorda o envio, que espera um pouco ([`Tempos::juntar`]) para levar de uma vez
//!   o que chegar junto, e nunca faz dois envios seguidos em menos de [`Tempos::minimo`].
//! - De [`Tempos::normal`] em [`Tempos::normal`] envia na mesma (rede de segurança: um resumo
//!   que ficou para depois, uma fila de antes).
//! - Depois de uma falha (sem rede, servidor em baixo, limite, sessão expirada) as voltas novas
//!   deixam de o acordar e a espera cresce ([`Tempos::falhas`]), até um envio correr bem.
//! - Ao fechar a app faz um último envio ([`Sinal::Sair`]), se o anterior correu bem. Quem
//!   fecha espera por ele com um prazo rígido; o que ficar segue no arranque seguinte.
//!
//! Corre numa thread só dele: nunca toca no agente nem na voz.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::{Pedido, Transport};

/// Os tempos do envio.
#[derive(Debug, Clone)]
pub struct Tempos {
    /// Do arranque da app ao primeiro envio (o jogo e a voz primeiro; dá tempo à conta de
    /// renovar a sessão).
    pub arranque: Duration,
    /// Da chegada de uma volta ao envio.
    pub juntar: Duration,
    /// Entre dois envios, no mínimo.
    pub minimo: Duration,
    /// Sem nada que o acorde.
    pub normal: Duration,
    /// Depois de 1, 2, 3… falhas seguidas (a última repete-se).
    pub falhas: [Duration; 4],
}

impl Default for Tempos {
    fn default() -> Self {
        let s = Duration::from_secs;
        Self {
            arranque: s(10),
            juntar: s(2),
            minimo: s(10),
            normal: s(120),
            falhas: [s(60), s(120), s(300), s(600)],
        }
    }
}

/// O que a thread do envio recebe.
pub enum Sinal {
    /// Há algo novo na fila.
    HaVoltas,
    /// A app vai fechar: um último envio, e avisa quando acabar.
    Sair(Sender<()>),
}

/// Que envio é.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modo {
    Normal,
    /// O último, ao fechar a app (ver [`AoSair`]).
    Sair,
}

/// A hora do próximo envio (sem relógio próprio: quem usa diz que horas são).
#[derive(Debug)]
pub struct Ritmo {
    tempos: Tempos,
    proximo: Instant,
    ultimo: Option<Instant>,
    falhas: usize,
}

impl Ritmo {
    pub fn novo(tempos: Tempos, agora: Instant) -> Self {
        Self {
            proximo: agora + tempos.arranque,
            tempos,
            ultimo: None,
            falhas: 0,
        }
    }

    /// Chegou algo à fila.
    pub fn ha_voltas(&mut self, agora: Instant) {
        if self.falhou() {
            return;
        }
        let mut quando = agora + self.tempos.juntar;
        if let Some(u) = self.ultimo {
            quando = quando.max(u + self.tempos.minimo);
        }
        // Nunca adia: quem já estava à espera segue à sua hora, com o que chegou agora.
        self.proximo = self.proximo.min(quando);
    }

    /// Acabou um envio.
    pub fn enviou(&mut self, agora: Instant, correu_bem: bool) {
        self.ultimo = Some(agora);
        let espera = if correu_bem {
            self.falhas = 0;
            self.tempos.normal
        } else {
            let e = self.tempos.falhas[self.falhas.min(self.tempos.falhas.len() - 1)];
            self.falhas = self.falhas.saturating_add(1);
            e
        };
        self.proximo = agora + espera;
    }

    /// Quanto falta para o próximo envio.
    pub fn espera(&self, agora: Instant) -> Duration {
        self.proximo.saturating_duration_since(agora)
    }

    /// O último envio falhou.
    pub fn falhou(&self) -> bool {
        self.falhas > 0
    }
}

/// O ciclo da thread do envio. `enviar` devolve se correu bem. Acaba com [`Sinal::Sair`] ou
/// quando já ninguém o pode acordar.
pub fn correr(rx: &Receiver<Sinal>, tempos: Tempos, mut enviar: impl FnMut(Modo) -> bool) {
    let mut ritmo = Ritmo::novo(tempos, Instant::now());
    loop {
        match rx.recv_timeout(ritmo.espera(Instant::now())) {
            Ok(Sinal::HaVoltas) => {
                ritmo.ha_voltas(Instant::now());
                continue;
            }
            Ok(Sinal::Sair(pronto)) => {
                if !ritmo.falhou() {
                    enviar(Modo::Sair);
                }
                let _ = pronto.send(());
                return;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let correu_bem = enviar(Modo::Normal);
        ritmo.enviou(Instant::now(), correu_bem);
    }
}

/// O transporte do último envio, ao fechar a app: depois de `acabou` já não começa nenhum
/// pedido, e nunca cria uma sessão na cloud (se a app fechasse antes de guardar o id dela,
/// o arranque seguinte criava outra). O resto pode repetir-se sem duplicar nada.
pub struct AoSair<'a> {
    pub transporte: &'a dyn Transport,
    pub acabou: &'a dyn Fn() -> bool,
}

impl Transport for AoSair<'_> {
    fn enviar(&self, p: &Pedido<'_>) -> Result<(u16, String), String> {
        if (self.acabou)() || p.url.ends_with("/rest/v1/sessions") {
            return Err("a app está a fechar".into());
        }
        self.transporte.enviar(p)
    }
}

/// De quanto em quanto tempo se vê se a app vai fechar, com um pedido a caminho.
const ESPREITAR: Duration = Duration::from_millis(50);

/// O transporte dos extras: cada pedido corre numa thread dele e, se a app for fechar, larga-se a
/// meio em vez de se esperar pela resposta (o prazo de quem fecha é o da última volta). O pedido
/// largado conta como falhado, e repeti-lo no arranque seguinte não duplica nada.
pub struct Largavel<'a, T> {
    pub transporte: Arc<T>,
    pub a_fechar: &'a dyn Fn() -> bool,
}

impl<T: Transport + Send + Sync + 'static> Transport for Largavel<'_, T> {
    fn enviar(&self, p: &Pedido<'_>) -> Result<(u16, String), String> {
        let fechar = || Err("a app está a fechar".to_string());
        if (self.a_fechar)() {
            return fechar();
        }
        let t = self.transporte.clone();
        let (metodo, url, tipo) = (p.metodo.to_string(), p.url.to_string(), p.tipo.to_string());
        let (bearer, apikey) = (p.bearer.map(str::to_string), p.apikey.to_string());
        let cabecalhos: Vec<(String, String)> = p
            .cabecalhos
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let corpo = p.corpo.to_vec();
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("extras-pedido".into())
            .spawn(move || {
                let cabecalhos: Vec<(&str, &str)> = cabecalhos
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.as_str()))
                    .collect();
                let _ = tx.send(t.enviar(&Pedido {
                    metodo: &metodo,
                    url: &url,
                    bearer: bearer.as_deref(),
                    apikey: &apikey,
                    tipo: &tipo,
                    cabecalhos: &cabecalhos,
                    corpo: &corpo,
                }));
            })
            .map_err(|_| "não foi possível fazer o pedido".to_string())?;
        loop {
            match rx.recv_timeout(ESPREITAR) {
                Ok(r) => return r,
                Err(RecvTimeoutError::Timeout) if (self.a_fechar)() => return fechar(),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err("erro interno".into()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    const S: fn(u64) -> Duration = Duration::from_secs;

    #[test]
    fn uma_volta_segue_em_segundos_e_as_que_chegam_juntas_vao_no_mesmo_envio() {
        let t0 = Instant::now();
        let mut r = Ritmo::novo(Tempos::default(), t0);
        assert_eq!(
            r.espera(t0),
            S(10),
            "primeiro envio pouco depois de arrancar"
        );
        r.enviou(t0 + S(11), true);
        assert_eq!(r.espera(t0 + S(11)), S(120));
        // Volta aos 60 s: segue daí a 2 s.
        r.ha_voltas(t0 + S(60));
        assert_eq!(r.espera(t0 + S(60)), S(2));
        // Outra 1 s depois não o adia.
        r.ha_voltas(t0 + S(61));
        assert_eq!(r.espera(t0 + S(61)), S(1));
        r.enviou(t0 + S(62), true);
        // Sem voltas novas: só a rede de segurança.
        assert_eq!(r.espera(t0 + S(62)), S(120));
    }

    #[test]
    fn nunca_dois_envios_colados() {
        let t0 = Instant::now();
        let mut r = Ritmo::novo(Tempos::default(), t0);
        r.enviou(t0, true);
        // Uma volta 1 s depois do envio: espera pelos 10 s.
        r.ha_voltas(t0 + S(1));
        assert_eq!(r.espera(t0 + S(1)), S(9));
    }

    #[test]
    fn falhas_seguidas_esperam_cada_vez_mais_e_as_voltas_novas_nao_acordam() {
        let t0 = Instant::now();
        let mut r = Ritmo::novo(Tempos::default(), t0);
        for espera in [60, 120, 300, 600, 600, 600] {
            r.enviou(t0, false);
            assert!(r.falhou());
            r.ha_voltas(t0 + S(1));
            assert_eq!(r.espera(t0 + S(1)), S(espera - 1));
        }
        // Correu bem: volta tudo ao normal.
        r.enviou(t0, true);
        assert!(!r.falhou());
        r.ha_voltas(t0 + S(30));
        assert_eq!(r.espera(t0 + S(30)), S(2));
        r.enviou(t0, false);
        assert_eq!(r.espera(t0), S(60), "a contagem das falhas recomeçou");
    }

    fn rapidos() -> Tempos {
        let ms = Duration::from_millis;
        Tempos {
            arranque: ms(1),
            juntar: ms(1),
            minimo: ms(1),
            normal: S(3_600),
            falhas: [S(3_600); 4],
        }
    }

    #[test]
    fn a_thread_acorda_com_as_voltas_e_faz_um_ultimo_envio_ao_sair() {
        let (tx, rx) = mpsc::channel();
        let (feito_tx, feito_rx) = mpsc::channel();
        let th = std::thread::spawn(move || {
            correr(&rx, rapidos(), |m| {
                feito_tx.send(m).unwrap();
                true
            });
        });
        let espera = || feito_rx.recv_timeout(S(30)).expect("devia ter enviado");
        assert_eq!(espera(), Modo::Normal, "o do arranque");
        // O próximo seria daqui a 1 h: é a volta que o acorda.
        tx.send(Sinal::HaVoltas).unwrap();
        assert_eq!(espera(), Modo::Normal);
        let (pronto, acabou) = mpsc::channel();
        tx.send(Sinal::Sair(pronto)).unwrap();
        acabou.recv_timeout(S(30)).expect("avisa quando acaba");
        assert_eq!(espera(), Modo::Sair);
        th.join().unwrap();
    }

    #[test]
    fn sem_rede_nao_se_prende_o_fecho_da_app() {
        let (tx, rx) = mpsc::channel();
        let (feito_tx, feito_rx) = mpsc::channel();
        let th = std::thread::spawn(move || {
            correr(&rx, rapidos(), |m| {
                feito_tx.send(m).unwrap();
                false
            });
        });
        assert_eq!(feito_rx.recv_timeout(S(30)).unwrap(), Modo::Normal);
        let (pronto, acabou) = mpsc::channel();
        tx.send(Sinal::Sair(pronto)).unwrap();
        acabou.recv_timeout(S(30)).expect("avisa logo");
        th.join().unwrap();
        assert!(feito_rx.try_recv().is_err(), "nem tenta o último envio");
    }

    /// Um servidor que recebe o pedido e nunca responde até o soltarem.
    struct Preso {
        chegou: Mutex<mpsc::Sender<(String, Vec<u8>)>>,
        soltar: Mutex<mpsc::Receiver<()>>,
    }

    impl Transport for Preso {
        fn enviar(&self, p: &Pedido<'_>) -> Result<(u16, String), String> {
            let quem = format!("{} {} {:?} {:?}", p.metodo, p.url, p.bearer, p.cabecalhos);
            let _ = self.chegou.lock().unwrap().send((quem, p.corpo.to_vec()));
            let _ = self.soltar.lock().unwrap().recv();
            Ok((201, "feito".into()))
        }
    }

    #[test]
    fn um_pedido_dos_extras_larga_se_quando_a_app_vai_fechar() {
        let (chegou, rx) = mpsc::channel();
        let (soltar_tx, soltar) = mpsc::channel::<()>();
        let preso = Arc::new(Preso {
            chegou: Mutex::new(chegou),
            soltar: Mutex::new(soltar),
        });
        let fechar = AtomicBool::new(false);
        let a_fechar = || fechar.load(Ordering::SeqCst);
        let t = Largavel {
            transporte: preso,
            a_fechar: &a_fechar,
        };
        let pedido = Pedido {
            metodo: "POST",
            url: "https://x/1",
            bearer: Some("token"),
            apikey: "chave",
            tipo: "application/zstd",
            cabecalhos: &[("x-upsert", "false")],
            corpo: b"abc",
        };
        // Sem nada a fechar espera pela resposta, e o pedido chega como se fez.
        soltar_tx.send(()).unwrap();
        assert_eq!(t.enviar(&pedido), Ok((201, "feito".into())));
        let (quem, corpo) = rx.recv_timeout(S(30)).unwrap();
        assert_eq!(
            quem,
            r#"POST https://x/1 Some("token") [("x-upsert", "false")]"#
        );
        assert_eq!(corpo, b"abc");
        // O servidor não responde e a app vai fechar: larga-o muito antes do prazo do pedido.
        thread::scope(|s| {
            let envio = s.spawn(|| {
                let t = Largavel {
                    transporte: t.transporte.clone(),
                    a_fechar: &|| fechar.load(Ordering::SeqCst),
                };
                t.enviar(&pedido)
            });
            rx.recv_timeout(S(30)).expect("o pedido saiu");
            let inicio = Instant::now();
            fechar.store(true, Ordering::SeqCst);
            assert_eq!(envio.join().unwrap(), Err("a app está a fechar".into()));
            assert!(inicio.elapsed() < Duration::from_millis(1_500));
        });
        // E já não começa mais nenhum.
        assert!(t.enviar(&pedido).is_err());
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn um_envio_preso_nao_passa_do_prazo_de_quem_fecha() {
        let (tx, rx) = mpsc::channel();
        let (livre_tx, livre_rx) = mpsc::channel::<()>();
        let (comecou_tx, comecou_rx) = mpsc::channel();
        let th = std::thread::spawn(move || {
            correr(&rx, rapidos(), |_| {
                let _ = comecou_tx.send(());
                let _ = livre_rx.recv();
                true
            });
        });
        comecou_rx.recv_timeout(S(30)).unwrap();
        // Uma volta grande a subir quando a app fecha.
        let (pronto, acabou) = mpsc::channel();
        tx.send(Sinal::Sair(pronto)).unwrap();
        assert!(
            acabou.recv_timeout(Duration::from_millis(50)).is_err(),
            "quem fecha desiste ao fim do prazo"
        );
        drop(livre_tx);
        th.join().unwrap();
    }
}
