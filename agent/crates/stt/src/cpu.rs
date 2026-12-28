//! O processador tem as instruções com que a biblioteca é compilada?
//!
//! Sem elas, a primeira conta rebentava o programa ("instrução ilegal"). Pergunta-se antes de
//! chamar a biblioteca. A lista é a de `agent/.cargo/config.toml` (há um teste que as compara):
//! as que têm os processadores Intel desde 2013 (Haswell) e AMD desde 2015, menos alguns Celeron
//! e Pentium.

/// O reconhecimento de voz funciona neste processador.
pub fn supported() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::is_x86_feature_detected!("sse4.2")
            && std::is_x86_feature_detected!("avx")
            && std::is_x86_feature_detected!("avx2")
            && std::is_x86_feature_detected!("bmi2")
            && std::is_x86_feature_detected!("fma")
            && std::is_x86_feature_detected!("f16c")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        true
    }
}

#[cfg(test)]
mod tests {
    /// Ligar uma instrução nova na compilação sem a perguntar aqui rebentava a app nos PCs que
    /// não a têm.
    #[test]
    fn every_instruction_of_the_build_is_checked() {
        let config = include_str!("../../../.cargo/config.toml");
        let flags = config
            .lines()
            .find_map(|l| l.strip_prefix("TRANSCRIBE_CMAKE_ARGS = \""))
            .expect("agent/.cargo/config.toml diz como se compila a biblioteca")
            .trim_end_matches('"');
        let mut on: Vec<&str> = flags
            .split_whitespace()
            .filter_map(|f| f.strip_prefix("-DGGML_")?.strip_suffix("=ON"))
            .collect();
        on.sort_unstable();
        assert_eq!(on, ["AVX", "AVX2", "BMI2", "F16C", "FMA", "SSE42"]);
        // Nunca as do PC onde se compila.
        assert!(flags.contains("-DGGML_NATIVE=OFF"));
    }
}
