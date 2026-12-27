# Textos de referência das licenças

Usados pelo `build.rs` da app só para os componentes que vão no instalador e **não trazem**
o ficheiro da licença no pacote (ex.: `webview2-com`, `symphonia`, `unic-*`). Cada texto é o
de referência da licença, copiado do ficheiro de um pacote do crates.io:

| Ficheiro | Copiado de |
|---|---|
| `MIT.txt` | `serde-1.0.230/LICENSE-MIT` |
| `Apache-2.0.txt` | `serde-1.0.230/LICENSE-APACHE` |
| `BSD-3-Clause.txt` | `brotli-8.0.4/LICENSE.BSD-3-Clause` (sem as 2 linhas de copyright da Dropbox) |
| `MPL-2.0.txt` | `cssparser-0.36.0/LICENSE` |

No MIT e no BSD-3-Clause, o `build.rs` junta antes do texto uma linha de copyright com os
autores que o pacote declara (ou "the <nome> authors", se não declara nenhum). Se aparecer um
componente sem texto e com uma licença que não esteja aqui, o build falha: junta-se o texto
de referência dessa licença a esta pasta.

## O modelo do reconhecimento de voz

Não é código nem vai no instalador, mas a app descarrega-o e usa-o. Entra na lista à mão
(`MODELO`, no `build.rs`), com dois textos:

| Ficheiro | O que é |
|---|---|
| `parakeet.txt` | De quem é (NVIDIA), a licença, onde está e o que se mudou nele, como a CC-BY-4.0 pede |
| `CC-BY-4.0.txt` | O texto da licença, de <https://creativecommons.org/licenses/by/4.0/legalcode.txt> |

As licenças do `transcribe.cpp`, do `ggml` e do resto que ele traz vêm do próprio pacote
(`LICENSE` e `THIRD-PARTY-LICENSES.md`). Faltam lá duas, que só estão escritas no próprio código:
a do llamafile (Mozilla) e a do YaRN. Estão em `transcribe-cpp-sys.txt`: o `build.rs` junta a cada
pacote o ficheiro desta pasta que tenha o nome dele. Quando a versão do pacote mudar, ver se
aparecem mais:

```
grep -rl "Copyright" <pacote>/ggml/src/ggml-cpu <pacote>/src
```
