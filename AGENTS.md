# Padrão Obrigatório de Documentação (`lx-snippingtool`)

Todo arquivo-fonte Rust (`.rs`) alterado ou criado neste repositório **DEVE** seguir e atualizar o padrão de documentação abaixo a cada edição:

## 1. Cabeçalho do Arquivo (`//!` na linha 1)

```rust
//! Módulo: `<nome do módulo>`
//! Objetivos: <objetivos principais e responsabilidade do módulo>.
//! Principais itens: <structs, enums, traits e funções principais>.
//! Última alteração: YYYY-MM-DD
```

- O campo `Última alteração` **deve** ser atualizado para a data da edição sempre que o arquivo for modificado.

## 2. Estruturas, Enums e Traits (`///`)

```rust
/// <Uma linha descrevendo por que o tipo existe e qual responsabilidade cumpre.>
/// Armazena: <campos ou variantes principais> | Principais métodos: <principais métodos ou "nenhum (tipo de dados)">.
```

## 3. Funções e Métodos (`///`, públicos e privados, exceto `#[test]`)

```rust
/// <Uma linha descrevendo o que a função faz.>
/// Input: <parâmetros de entrada> | Output: <valor de retorno ou efeito colateral>.
```

## 4. Regras de Qualidade e Verificação

- `lx-snip-core` mantém `#![warn(missing_docs)]` ativo: qualquer item público sem documentação gera erro no Clippy (`-D warnings`).
- Envolva nomes de tipos/caminhos entre crases `` ` `` (evite `[referência]` sem crases para não gerar avisos do `rustdoc`).
- Antes de concluir qualquer alteração, execute e garanta saída zero em:
  - `cargo fmt --check`
  - `cargo test --workspace`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo doc --workspace --no-deps`

## 5. Delegação ao Qwen local

`scripts/qwen.sh` liga o Qwen local (PolyStrata em `http://localhost:8091`); no modo `auto`, fica ativo quando o servidor responde (`scripts/qwen.sh status`).

- **Divisão do trabalho:** o agente principal escreve a especificação e os testes de aceite, revisa o diff e decide; o Qwen implementa, escreve testes unitários e os executa. O agente principal só implementa depois que o Qwen escalar, ou quando a correção for menor que o próprio pedido.
- **Tipos de tarefa:** `core` (só `crates/lx-snip-core/`), `app` (só `crates/lx-snippingtool/` e o `.desktop` principal), `unit-tests`, `docs` e `pr-triage`. Desde a fase 2 o Opus escreve a especificação e os testes de aceite e o Qwen implementa, inclusive no tipo `app`; captura, portal, PipeWire e interface dependem de um desktop real, então o agente principal revisa o diff com rigor extra e o usuário valida no desktop.
- **Modo:** prefira `scripts/qwen.sh session <tarefa> --prompt-file <especificação>` em segundo plano, acompanhando o log e corrigindo com `steer`; `agent` só quando `session` não puder ser usado.
- **Isolamento:** use um worktree próprio e limpo por tarefa, com os testes de aceite já em um commit. O `freehand` não pede permissão e roda comandos com o acesso do usuário; o worktree e a verificação não são uma sandbox.
- **Verificação:** `scripts/quality-gate.sh` barra arquivos protegidos ou fora do escopo, confere o cabeçalho da seção 1 e roda `fmt`, `clippy`, `doc` e `test`. O Qwen não faz commit nem push.
- **Revisão obrigatória:** passar na verificação não prova que o código está certo. Leia o diff e compare o comportamento com a especificação antes de aceitar.
