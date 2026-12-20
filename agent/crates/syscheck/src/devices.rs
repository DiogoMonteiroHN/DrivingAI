//! Áudio (saída para a voz e microfone), volante/comandos e firewall.
//!
//! Só lê o que o sistema publica (dispositivos de som e a lista de comandos de jogo do
//! Windows); nunca abre o som nem o microfone.

use crate::{Check, Status};

/// Nome legível e curto (os nomes vêm do sistema: sem controlo nem textos enormes).
fn limpo(s: &str) -> String {
    let t: String = s.chars().filter(|c| !c.is_control()).take(80).collect();
    t.trim().to_string()
}

/// Saída de som e microfone predefinidos (nomes), lidos com o cpal.
pub fn read_audio() -> (Option<String>, Option<String>) {
    use cpal::traits::{DeviceTrait, HostTrait};
    let host = cpal::default_host();
    let nome = |d: Option<cpal::Device>| {
        d.map(|d| {
            d.description()
                .map(|x| limpo(x.name()))
                .ok()
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| "sem nome".into())
        })
    };
    (
        nome(host.default_output_device()),
        nome(host.default_input_device()),
    )
}

/// Sem saída de som não há voz; sem microfone, o botão de falar não serve (o resto sim).
pub fn audio_check(output: Option<&str>, input: Option<&str>) -> Check {
    let title = "Áudio: saída para a voz e microfone";
    match (output, input) {
        (Some(o), Some(i)) => Check::new(
            "audio",
            title,
            Status::Ok,
            format!("som: {}; microfone: {}", limpo(o), limpo(i)),
        ),
        (Some(o), None) => Check::new(
            "audio",
            title,
            Status::Warn,
            format!("som: {}; sem microfone", limpo(o)),
        )
        .fix("Liga um microfone (ou os auscultadores com microfone) para falar com o engenheiro. A voz funciona sem ele."),
        (None, _) => Check::new("audio", title, Status::Fail, "sem saída de som")
            .fix("Liga colunas ou auscultadores e escolhe-os como saída predefinida no Windows: sem isso não ouves o engenheiro."),
    }
}

/// Comandos de jogo instalados no Windows (volantes, pedais, comandos): nomes que o
/// Windows guarda em `HKCU\System\CurrentControlSet\Control\MediaProperties\PrivateProperties\Joystick\OEM`.
#[cfg(windows)]
pub fn read_controllers() -> Option<Vec<String>> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let oem = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(
            r"System\CurrentControlSet\Control\MediaProperties\PrivateProperties\Joystick\OEM",
        )
        .ok()?;
    let mut out: Vec<String> = oem
        .enum_keys()
        .filter_map(Result::ok)
        .take(64)
        .filter_map(|k| {
            oem.open_subkey(&k)
                .ok()?
                .get_value::<String, _>("OEMName")
                .ok()
        })
        .map(|n| limpo(&n))
        .filter(|n| !n.is_empty())
        .collect();
    out.sort();
    out.dedup();
    Some(out)
}

#[cfg(not(windows))]
pub fn read_controllers() -> Option<Vec<String>> {
    None
}

/// Volante, pedais ou comando. Sem nenhum: aviso (com teclado também se joga, mas o botão
/// de falar com o engenheiro é no volante ou comando).
pub fn wheel_check(found: Option<&[String]>) -> Check {
    let title = "Volante e pedais";
    match found {
        None => Check::new("wheel", title, Status::Unknown, "só se lê no Windows")
            .fix("Nada a fazer."),
        Some([]) => Check::new(
            "wheel",
            title,
            Status::Warn,
            "nenhum volante nem comando instalado",
        )
        .fix("Liga o volante (ou comando) antes de abrir o jogo. O botão para falar com o engenheiro escolhe-se no jogo."),
        Some(list) => {
            let n = list.len();
            let mostra: Vec<&str> = list.iter().take(4).map(String::as_str).collect();
            let mais = if n > 4 { format!(" e mais {}", n - 4) } else { String::new() };
            Check::new(
                "wheel",
                title,
                Status::Ok,
                format!("{}{mais}", mostra.join(", ")),
            )
        }
    }
}

/// Firewall: o jogo no mesmo PC envia para 127.0.0.1 (a firewall não bloqueia). Só conta
/// quando o jogo está noutro PC ou numa consola. Se os dados do jogo já chegaram, está bem.
pub fn firewall_check(game_heard: Option<bool>, port: u16) -> Check {
    let title = "Firewall do Windows (telemetria)";
    match game_heard {
        Some(true) => Check::new(
            "firewall",
            title,
            Status::Ok,
            "os dados do jogo chegam à app",
        ),
        _ => Check::new(
            "firewall",
            title,
            Status::Unknown,
            "por confirmar: ainda não chegaram dados do jogo",
        )
        .fix(format!(
            "Com o jogo neste PC, nada a fazer. Se o jogo está noutro PC ou numa consola, quando o Windows perguntar, permite o LapsMate nas redes privadas (porta UDP {port})."
        )),
    }
}
