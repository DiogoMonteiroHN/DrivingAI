//! Voz da ElevenLabs para o que não é tempo real (PLANO §6, regra da voz): a app manda o
//! texto ao nosso servidor (função `voz`, com a sessão do piloto) e recebe o som. A chave
//! da ElevenLabs nunca está no PC.

use serde_json::json;

use crate::preferencias::Falha;
use crate::{Config, Pedido, Transport};

/// O som que o servidor devolve: PCM 16 bits, mono, 24 kHz.
pub const TAXA: u32 = 24_000;
/// Som maior do que isto não se aceita (o servidor também limita).
pub const MAX_BYTES: u64 = 4 * 1024 * 1024;
/// O mesmo limite de texto do servidor.
pub const MAX_CHARS: usize = 600;

/// As línguas da voz: as ativas do registo (`agent/voice/locales.yaml`).
pub use crate::linguas::LINGUAS;

/// Pede o som do `texto` na voz da `lingua`. Devolve as amostras (−1 a 1, 24 kHz, mono).
pub fn pedir(
    cfg: &Config,
    t: &dyn Transport,
    token: &str,
    texto: &str,
    lingua: &str,
) -> Result<Vec<f32>, Falha> {
    // Como o servidor: espaços juntos, sem caracteres de controlo; o tamanho contado como lá
    // (unidades UTF-16).
    let texto = texto.split_whitespace().collect::<Vec<_>>().join(" ");
    let texto = texto.as_str();
    if texto.is_empty()
        || texto.encode_utf16().count() > MAX_CHARS
        || texto.chars().any(char::is_control)
        || !LINGUAS.contains(&lingua)
    {
        return Err(Falha::Recusada(0));
    }
    let corpo = json!({ "texto": texto, "lingua": lingua }).to_string();
    let r = t.enviar_bytes(
        &Pedido {
            metodo: "POST",
            url: &format!("{}/functions/v1/voz", cfg.url()),
            bearer: Some(token),
            apikey: cfg.anon_key(),
            tipo: "application/json",
            cabecalhos: &[],
            corpo: corpo.as_bytes(),
        },
        MAX_BYTES,
    );
    match r {
        Ok((200, b)) if !b.is_empty() && b.len() % 2 == 0 => Ok(b
            .chunks_exact(2)
            .map(|c| f32::from(i16::from_le_bytes([c[0], c[1]])) / 32_768.0)
            .collect()),
        Ok((200, _)) => Err(Falha::Passageira("som inválido".into())),
        Ok((401, _)) => Err(Falha::Expirada),
        Ok((c @ (400 | 403 | 413 | 422), _)) => Err(Falha::Recusada(c)),
        Ok((c, _)) => Err(Falha::Passageira(format!("o servidor respondeu {c}"))),
        Err(e) => Err(Falha::Passageira(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Falso(
        Result<(u16, Vec<u8>), String>,
        std::cell::RefCell<Vec<String>>,
    );
    impl Transport for Falso {
        fn enviar(&self, _: &Pedido<'_>) -> Result<(u16, String), String> {
            unreachable!()
        }
        fn enviar_bytes(&self, p: &Pedido<'_>, max: u64) -> Result<(u16, Vec<u8>), String> {
            assert_eq!(max, MAX_BYTES);
            self.1
                .borrow_mut()
                .push(format!("{} {}", p.url, String::from_utf8_lossy(p.corpo)));
            self.0.clone()
        }
    }
    fn cfg() -> Config {
        Config::new("https://abc.supabase.co", "anon").unwrap()
    }

    #[test]
    fn pede_ao_nosso_servidor_e_le_o_pcm() {
        let t = Falso(Ok((200, vec![0, 0, 0, 0x40, 0, 0xC0])), Default::default());
        let s = pedir(&cfg(), &t, "tok", "Boa sessão.", "pt-PT").unwrap();
        assert_eq!(s, vec![0.0, 0.5, -0.5]);
        let v = t.1.borrow();
        assert!(v[0].starts_with("https://abc.supabase.co/functions/v1/voz "));
        assert!(v[0].contains("\"lingua\":\"pt-PT\""));
    }

    #[test]
    fn recusa_o_que_nao_deve_sair_e_classifica_as_respostas() {
        let t = Falso(Ok((200, vec![0, 0])), Default::default());
        assert_eq!(pedir(&cfg(), &t, "t", "", "pt-PT"), Err(Falha::Recusada(0)));
        assert_eq!(
            pedir(&cfg(), &t, "t", "a", "fr-FR"),
            Err(Falha::Recusada(0))
        );
        assert_eq!(
            pedir(&cfg(), &t, "t", &"a".repeat(601), "pt-PT"),
            Err(Falha::Recusada(0))
        );
        assert!(t.1.borrow().is_empty(), "nada saiu do PC");
        let impar = Falso(Ok((200, vec![1, 2, 3])), Default::default());
        assert!(matches!(
            pedir(&cfg(), &impar, "t", "a", "pt-PT"),
            Err(Falha::Passageira(_))
        ));
        let exp = Falso(Ok((401, vec![])), Default::default());
        assert_eq!(pedir(&cfg(), &exp, "t", "a", "pt-PT"), Err(Falha::Expirada));
        let lim = Falso(Ok((429, vec![])), Default::default());
        assert!(matches!(
            pedir(&cfg(), &lim, "t", "a", "pt-PT"),
            Err(Falha::Passageira(_))
        ));
    }
}
