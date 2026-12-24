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

/// O que o sistema diz da saída de som e do microfone predefinidos (nomes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Audio {
    pub output: Option<String>,
    pub input: Option<String>,
}

/// Lê os dispositivos de som ativos que o Windows regista (só leitura do registo, sem abrir
/// o som: a biblioteca de áudio rebentava em PCs sem placa de som). `output`/`input` têm o
/// nome do primeiro ativo; `None` se não deu para ler (ou fora do Windows).
#[cfg(windows)]
pub fn read_audio() -> Option<Audio> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
    let base = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio",
            KEY_READ,
        )
        .ok()?;
    // DEVICE_STATE_ACTIVE = 1; o nome é PKEY_Device_DeviceDesc.
    let ativo = |tipo: &str| -> Option<Option<String>> {
        let k = base.open_subkey_with_flags(tipo, KEY_READ).ok()?;
        let mut nomes: Vec<String> = k
            .enum_keys()
            .filter_map(Result::ok)
            .take(64)
            .filter_map(|id| k.open_subkey_with_flags(&id, KEY_READ).ok())
            .filter(|d| d.get_value::<u32, _>("DeviceState").ok() == Some(1))
            .map(|d| {
                d.open_subkey_with_flags("Properties", KEY_READ)
                    .ok()
                    .and_then(|p| {
                        p.get_value::<String, _>("{a45c254e-df1c-4efd-8020-67d146a850e0},2")
                            .ok()
                    })
                    .map(|n| limpo(&n))
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| "sem nome".into())
            })
            .collect();
        nomes.sort();
        Some(nomes.into_iter().next())
    };
    Some(Audio {
        output: ativo("Render")?,
        input: ativo("Capture")?,
    })
}

#[cfg(not(windows))]
pub fn read_audio() -> Option<Audio> {
    None
}

/// Sem saída de som não há voz do engenheiro.
pub fn audio_check(a: Option<&Audio>) -> Check {
    let title = "Saída de som (voz do engenheiro)";
    match a {
        None => Check::new("audio", title, Status::Unknown, "não deu para ler")
            .fix("Confirma que ouves o som do Windows nos auscultadores ou colunas."),
        Some(Audio { output: Some(o), .. }) => Check::new(
            "audio",
            title,
            Status::Ok,
            format!("saída ativa: {}", limpo(o)),
        ),
        Some(Audio { output: None, .. }) => Check::new("audio", title, Status::Fail, "sem saída de som")
            .fix("Liga colunas ou auscultadores e escolhe-os como saída predefinida no Windows: sem isso não ouves o engenheiro.")
            .disables("voz do engenheiro"),
    }
}

/// O microfone serve para falar com o engenheiro; sem ele, o resto funciona. Só se diz que
/// foi encontrado (as definições de privacidade do Windows podem bloqueá-lo).
pub fn mic_check(a: Option<&Audio>) -> Check {
    let title = "Microfone (falar com o engenheiro)";
    match a {
        None => Check::new("mic", title, Status::Unknown, "não deu para ler")
            .fix("Confirma que o microfone aparece nas definições de som do Windows."),
        Some(Audio { input: Some(i), .. }) => Check::new(
            "mic",
            title,
            Status::Ok,
            format!("microfone encontrado: {}", limpo(i)),
        ),
        Some(Audio { input: None, .. }) => Check::new("mic", title, Status::Warn, "nenhum microfone encontrado")
            .fix("Liga um microfone (ou auscultadores com microfone) para falar com o engenheiro. A voz funciona sem ele."),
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

/// Volante, pedais ou comando. A lista do Windows guarda também os que já foram ligados
/// (e alguns programas dos fabricantes escrevem lá): não prova que estejam ligados agora,
/// por isso nunca fica verde. Sem nenhum: aviso.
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
        .fix("Liga o volante (ou comando) antes de abrir o jogo. O botão para falar com o engenheiro escolhe-se nesta janela, em \"Botão do volante para falar\"."),
        Some(list) => {
            let n = list.len();
            let mostra: Vec<&str> = list.iter().take(4).map(String::as_str).collect();
            let mais = if n > 4 { format!(" e mais {}", n - 4) } else { String::new() };
            Check::new(
                "wheel",
                title,
                Status::Unknown,
                format!("o Windows conhece: {}{mais}", mostra.join(", ")),
            )
            .fix("Podem não estar ligados agora: confirma que o volante está ligado antes de abrir o jogo.")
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
            "Com o jogo neste PC, nada a fazer. Se o jogo está noutro PC ou numa consola, permite a app nas redes privadas quando o Windows perguntar; se já recusaste, muda em Segurança do Windows > Firewall e proteção de rede > Permitir uma aplicação através da firewall (porta UDP {port})."
        )),
    }
}
