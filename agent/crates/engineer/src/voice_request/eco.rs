//! As frases do próprio engenheiro, que o microfone pode apanhar das colunas: não são pedidos do piloto.
//!
//! Tiradas do catálogo da voz da app (`agent/voice/catalog`). Só estão aqui as que se pareciam com um pedido e
//! que um piloto não diria: "a **tua** melhor volta foi…", "**falo** mais depressa". "Modo corrida" e "box, box"
//! também são frases dele, mas são as mesmas palavras que o piloto diz: só pelo texto não se distinguem.

use crate::Lingua;

struct Dele {
    /// Em qualquer parte da frase.
    pedacos: &'static [&'static str],
    /// A frase toda, sem ser uma pergunta: "janela de paragem aberta?" já é do piloto.
    inteiras: &'static [&'static str],
}

const PT: Dele = Dele {
    pedacos: &[
        "tua melhor",
        "sua melhor volta",
        "melhor volta pessoal",
        "falo mais",
        "vou falar mais",
        "dou te mais",
        "vou te dar mais",
        "digo so o essencial",
        "falo so o essencial",
        "janela para nesta volta",
        "janela pare nesta volta",
        "saidas suaves",
        "o pe antes das",
        "pede se no jogo",
    ],
    inteiras: &[
        "janela de paragem aberta",
        "janela de parada aberta",
        "defende por dentro",
    ],
};

const ES: Dele = Dele {
    pedacos: &[
        "tu mejor",
        "mejor vuelta personal",
        "hablo mas",
        "te doy mas",
        "ventana para en esta vuelta",
        "salidas suaves",
        "se pide en el juego",
    ],
    inteiras: &["ventana de parada abierta"],
};

const EN: Dele = Dele {
    pedacos: &[
        "your best",
        "last time you",
        "ill speak",
        "ill give you",
        "window box this lap",
        "raining box for",
        "request the stop in the game",
    ],
    inteiras: &["pit window open", "well box on"],
};

/// Esta frase é do engenheiro? `words`: sem acentos, minúsculas.
pub(super) fn do_engenheiro(words: &[&str], lingua: Lingua, pergunta: bool) -> bool {
    let d = match lingua {
        Lingua::PtPt | Lingua::PtBr => &PT,
        Lingua::EsEs => &ES,
        Lingua::EnGb => &EN,
    };
    let igual = |w: &[&str], frase: &str| w.iter().copied().eq(frase.split(' '));
    let tem = |frase: &&str| {
        let k = frase.split(' ').count();
        words.windows(k).any(|w| igual(w, frase))
    };
    let inteira = || d.inteiras.iter().any(|f| igual(words, f)) || diz_quanto(words);
    d.pedacos.iter().any(tem) || !pergunta && inteira()
}

/// "A dois segundos do carro da frente": quem diz quantos são não pergunta a quanto está.
fn diz_quanto(words: &[&str]) -> bool {
    let pergunta = |w: &&str| {
        ["quant", "cuant", "many", "how", "onde", "donde", "where"]
            .iter()
            .any(|p| w.starts_with(p))
    };
    let de_segundo = |w: &&str| w.starts_with("decim") || UNIDADES.contains(w);
    words.iter().skip(1).any(de_segundo) && !words.iter().any(pergunta)
}

const UNIDADES: &[&str] = &[
    "segundo", "segundos", "second", "seconds", "tenth", "tenths",
];
