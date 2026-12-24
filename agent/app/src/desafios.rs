//! Briefing do desafio (passo 3.8): no início de cada sessão, se a conta tem desafios para
//! esta pista e este carro (`meus_desafios`), o engenheiro diz a margem para a volta ideal e a curva onde
//! mais se perde. Não é tempo real: vai pela voz da conversa (ElevenLabs nos planos pagos,
//! voz do Windows no grátis). Uma vez por sessão. Numa thread própria: nunca atrasa a
//! telemetria nem a voz em pista.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use drivingai_cloud::desafios::{self, Desafio};
use drivingai_cloud::preferencias::Falha;
use drivingai_cloud::{Config, Https};

use crate::agent::Agent;
use crate::conta::Conta;

/// De quanto em quanto tempo se vê se começou uma sessão nova.
const A_CADA: Duration = Duration::from_secs(10);
/// Os desafios da conta guardam-se este tempo (mudam devagar).
const VALIDADE: Duration = Duration::from_secs(10 * 60);

pub fn iniciar(log: Arc<drivingai_diag::Log>, conta: Arc<Conta>, agent: Arc<Agent>) {
    let Some(cfg) = Config::from_build() else {
        return;
    };
    let _ = thread::Builder::new()
        .name("desafios".into())
        .spawn(move || {
            let mut estado = Estado::default();
            loop {
                thread::sleep(A_CADA);
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    passo(&cfg, &conta, &agent, &log, &mut estado)
                }));
                if r.is_err() {
                    // Fica registado e segue (um erro numa sessão não apaga as outras).
                    log.warn("desafios", "erro interno no briefing do desafio");
                }
            }
        });
}

#[derive(Default)]
struct Estado {
    /// A sessão do jogo que já teve o briefing do programa do dia.
    programa: Option<u32>,
    /// O programa dito hoje (dia UTC): recomeçar o treino não o repete no mesmo dia.
    dito_hoje: Option<(u64, &'static str)>,
    /// A sessão do jogo que já teve briefing.
    feita: Option<u32>,
    /// Os desafios lidos, de que conta e quando.
    lidos: Option<(String, Instant, Vec<Desafio>)>,
    /// O briefing do desafio semanal (4.9), depois deste e antes do programa do dia.
    semanal: crate::desafio_semanal::Estado,
}

fn passo(
    cfg: &Config,
    conta: &Conta,
    agent: &Agent,
    log: &drivingai_diag::Log,
    estado: &mut Estado,
) {
    let Some((sessao, pista, carro, condicao)) = agent.track_now() else {
        return;
    };
    if estado.feita == Some(sessao) {
        // Depois do desafio da pista (dito ou não), o desafio semanal (4.9) e depois o
        // programa do dia (3.4), um de cada vez, também com a voz calada.
        if !crate::desafio_semanal::semanal(
            cfg,
            conta,
            agent,
            log,
            &mut estado.semanal,
            (sessao, pista, &carro, condicao),
        ) {
            return;
        }
        programa_do_dia(cfg, conta, agent, log, estado, sessao);
        return;
    }
    // Só na garagem ou parado nas boxes, com a voz calada: em pista nunca (regra da voz).
    // Se o piloto já saiu, fica para a próxima vez que parar nesta sessão.
    if !agent.quiet_for_briefing() {
        return;
    }
    let (Some(uid), Some(token)) = (conta.piloto(), conta.access_token()) else {
        return;
    };
    let frescos = estado
        .lidos
        .as_ref()
        .is_some_and(|(u, quando, _)| *u == uid && quando.elapsed() < VALIDADE);
    if !frescos {
        match desafios::buscar(cfg, &Https::default(), &token) {
            Ok(l) => estado.lidos = Some((uid, Instant::now(), l)),
            Err(Falha::Expirada) => {
                conta.renovar();
                return;
            }
            Err(Falha::Recusada(c)) => {
                log.warn("desafios", format!("a conta recusou os desafios ({c})"));
                estado.feita = Some(sessao);
                return;
            }
            // Rede: tenta outra vez daqui a pouco (ainda antes de sair, normalmente).
            Err(Falha::Passageira(_)) => return,
        }
    }
    estado.feita = Some(sessao);
    let Some((_, _, lista)) = &estado.lidos else {
        return;
    };
    let pista = format!("pista:{pista}");
    let cond = crate::voltas::condicao(condicao);
    let Some(d) = desafios::desta_pista(lista, &pista, &carro, cond) else {
        return;
    };
    if let Some(texto) = drivingai_engineer::challenge_briefing(
        d.margem_ms,
        d.curva,
        d.curva_perda_ms,
        agent.lingua(),
    ) && agent.say_conversation(sessao, &texto)
    {
        log.info("desafios", "briefing do desafio desta pista");
    }
}

/// Briefing do programa de treino do dia (passo 3.4): só num treino livre, parado nas boxes
/// com a voz calada, uma vez por sessão; só com o áudio gravado (sem ele, não se diz nada).
fn programa_do_dia(
    cfg: &Config,
    conta: &Conta,
    agent: &Agent,
    log: &drivingai_diag::Log,
    estado: &mut Estado,
    sessao: u32,
) {
    if estado.programa == Some(sessao) {
        return;
    }
    if !agent.is_practice() {
        estado.programa = Some(sessao);
        return;
    }
    if !agent.quiet_for_briefing() {
        return;
    }
    let Some(token) = conta.access_token() else {
        return;
    };
    let id = match drivingai_cloud::programa::do_dia(cfg, &Https::default(), &token) {
        Ok(id) => id,
        Err(Falha::Expirada) => {
            conta.renovar();
            return;
        }
        Err(Falha::Recusada(c)) => {
            log.warn(
                "programa",
                format!("a conta recusou o programa do dia ({c})"),
            );
            None
        }
        // Rede: tenta outra vez daqui a pouco.
        Err(Falha::Passageira(_)) => return,
    };
    let Some(id) = id else {
        estado.programa = Some(sessao);
        return;
    };
    let hoje = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400);
    if estado.dito_hoje == Some((hoje, id)) {
        estado.programa = Some(sessao);
        return;
    }
    let Some(texto) = drivingai_engineer::speech::program_briefing(id) else {
        estado.programa = Some(sessao);
        return;
    };
    // Confirmado outra vez ao falar (o pedido pode ter demorado). Se já não for o momento,
    // tenta-se na próxima paragem desta sessão.
    if agent.say_recorded(sessao, texto) {
        estado.programa = Some(sessao);
        estado.dito_hoje = Some((hoje, id));
        log.info("programa", "briefing do programa do dia");
    } else if !agent.is_practice() || !agent.has_recording(texto) {
        estado.programa = Some(sessao);
    }
}

#[cfg(test)]
mod tests {
    /// Cada programa que a cloud pode devolver tem uma frase gravada para o briefing (sem
    /// frase, o engenheiro calava-se e o programa nunca se dizia).
    #[test]
    fn todos_os_programas_da_cloud_tem_frase() {
        for id in drivingai_cloud::programa::PROGRAMAS {
            assert!(
                drivingai_engineer::speech::program_briefing(id).is_some(),
                "{id} sem frase"
            );
        }
    }
}
