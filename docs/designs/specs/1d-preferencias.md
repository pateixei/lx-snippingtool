# Tarefa 1D.2 — preferências de destino e notificação (`lx-snip-core`)

Altere só `crates/lx-snip-core/src/config.rs` e `src/delivery.rs` (atualize os cabeçalhos).
Não mude `Cargo.toml`. Testes de aceite: `crates/lx-snip-core/tests/preferences_tests.rs`
(não altere). Siga o `AGENTS.md`.

1. `AfterCapture` passa a derivar `Serialize` e `Deserialize` com `rename_all = "kebab-case"`
   (`copy`, `edit`, `copy-edit`).
2. `AppConfig` ganha:
   - `after_capture: Option<AfterCapture>` — destino preferido; `None` (padrão) mantém o
     comportamento do ponto de entrada.
   - `notify: bool` — notificar após copiar; padrão `true`, que é o comportamento atual.
3. Arquivos antigos, sem as chaves novas, continuam carregando com esses padrões e sem
   alterar as demais preferências.
4. Ajuste os testes unitários existentes em `config.rs` que constroem `AppConfig` por inteiro,
   sem enfraquecer nenhuma asserção.
