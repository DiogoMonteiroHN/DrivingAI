//! O que se escreve no ecrã: as sessões uma a uma, e o total só das que contam.

use std::fmt::Write as _;

use super::analise::analisa;
use super::leitura::{Lido, Tipo};

/// `confirmadas`: os números das sessões desconhecidas que o piloto diz que foram corridas com um carro de 2026.
pub fn relatorio(lido: &Lido, confirmadas: &[usize]) -> String {
    let mut t = String::new();
    let mut diz = |l: String| {
        let _ = writeln!(t, "{l}");
    };
    diz(format!(
        "{} ficheiros; {} não são voltas nem extras; {} voltas têm os extras de outra, e não contam.",
        lido.ficheiros, lido.estranhos, lido.trocados
    ));
    diz("Curvas pela ordem das travagens, e não pelo número oficial.\n".into());
    let (mut corridas, mut vistos, mut falaria) = (0, 0, 0);
    let mut por_saber = Vec::new();
    for (i, s) in lido.sessoes.iter().enumerate() {
        let n = i + 1;
        let confirmada = confirmadas.contains(&n);
        let (conta, tipo) = match &s.tipo {
            Tipo::Corrida2026 => (true, "corrida com carro de 2026".into()),
            Tipo::Outra(o) => (false, format!("{o}: à parte, não conta para o total")),
            Tipo::Desconhecida if confirmada => (true, "corrida que confirmaste".into()),
            Tipo::Desconhecida => (
                false,
                "tipo de sessão e carro desconhecidos: não conta para o total".into(),
            ),
        };
        // Sem o nome da pasta: é o identificador da sessão do piloto.
        diz(format!(
            "Sessão {n} ({} voltas guardadas; {tipo})",
            s.guardadas
        ));
        if s.voltas.is_empty() {
            diz("  sem os canais da bateria\n".into());
            continue;
        }
        let a = analisa(&s.voltas);
        if conta {
            corridas += 1;
            vistos += a.casos().filter(|c| c.regra.is_some()).count();
            falaria += a.casos().filter(|c| c.falaria()).count();
        } else if s.tipo == Tipo::Desconhecida {
            por_saber.push(n.to_string());
        }
        diz(a.texto());
    }
    diz(format!(
        "Ao todo, em {corridas} corridas com carros de 2026: ficou sem bateria {vistos} vezes, e a regra falaria em {falaria}."
    ));
    if !por_saber.is_empty() {
        let quais = por_saber.join(" ");
        diz(format!(
            "Por saber o que foram: {quais}. As que foram corridas com um carro de 2026 contam se escreveres os números delas depois da pasta."
        ));
    }
    diz("Estes ficheiros não dizem os pneus, onde iam os outros carros, nem se havia Safety Car ou bandeira amarela.".into());
    diz("Também não têm soma de controlo: um que se estragou pode não se notar. Desconfia de um caso sozinho.".into());
    diz(
        "Vê 20 a 30 casos à mão: se 8 em cada 10 estiverem certos e nenhum for falso, pode falar."
            .into(),
    );
    t
}
