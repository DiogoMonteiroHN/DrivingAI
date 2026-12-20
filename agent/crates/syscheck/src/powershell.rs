//! Correr um script constante no PowerShell do Windows, com tempo limite.
//!
//! Caminho completo (nunca um `powershell.exe` posto ao lado da app), sem perfil, sem
//! janela, script em `-EncodedCommand` (nunca leva texto de fora) e saída limitada.

/// `-EncodedCommand`: o script em UTF-16LE e Base64.
pub fn encoded_command(script: &str) -> String {
    const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for k in 0..4 {
            if k <= c.len() {
                out.push(char::from(B64[(n >> (18 - 6 * k)) as usize & 63]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Saída máxima lida (o script só escreve umas linhas).
#[cfg(windows)]
const MAX_OUTPUT: u64 = 64 * 1024;

/// Corre o script e devolve o que escreveu, ou `None` (erro ou tempo esgotado).
#[cfg(windows)]
pub fn run(script: &'static str, timeout: std::time::Duration) -> Option<String> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let exe =
        std::path::PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut child = Command::new(exe)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-EncodedCommand",
            &encoded_command(script),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .ok()?;
    // Um só prazo para tudo: ler a saída e esperar que o processo acabe.
    let deadline = std::time::Instant::now() + timeout;
    let stdout = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut b = Vec::new();
        let ok = stdout.take(MAX_OUTPUT).read_to_end(&mut b).is_ok();
        let _ = tx.send(ok.then_some(b));
    });
    // Só conta uma saída completa (fim do texto) de um PowerShell que terminou bem.
    let out = rx.recv_timeout(timeout).ok().flatten();
    let ended_ok = match out {
        Some(_) => wait_ok(&mut child, deadline),
        None => false,
    };
    let _ = child.kill();
    let _ = child.wait();
    out.filter(|_| ended_ok)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Espera (até `deadline`) que o processo acabe e diz se acabou com sucesso.
#[cfg(windows)]
fn wait_ok(child: &mut std::process::Child, deadline: std::time::Instant) -> bool {
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            _ => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn encodes_like_powershell_expects() {
        assert_eq!(super::encoded_command("a"), "YQA=");
        assert_eq!(super::encoded_command("ab"), "YQBiAA==");
    }
}
