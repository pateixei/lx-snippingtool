# Tarefa 1D.1 — política de entrega (`lx-snip-core`)

Crie `crates/lx-snip-core/src/delivery.rs` e registre `pub mod delivery;` em `lib.rs` (atualize o
cabeçalho). Não altere outros módulos, `Cargo.toml` nem os testes. Os testes de aceite estão em
`crates/lx-snip-core/tests/delivery_tests.rs` e definem o resultado. Siga o `AGENTS.md`.
Função pura, sem I/O.

## API (derive `Debug, Clone, Copy, PartialEq, Eq`; `Default` onde indicado)

```rust
pub enum EntryPoint { #[default] Window, Quick }        // Default
pub enum AfterCapture { Copy, Edit, CopyEdit }
#[derive(Default)]
pub struct DeliveryRequest {
    pub origin: EntryPoint,
    pub after: Option<AfterCapture>,  // escolha explícita
    pub auto_copy: bool,              // preferências
    pub history: bool,
    pub auto_save: bool,
    pub notify: bool,
    pub private: bool,
}
pub struct DeliveryPlan { pub copy: bool, pub edit: bool, pub notify: bool, pub history: bool, pub auto_save: bool }
pub fn resolve(request: DeliveryRequest) -> DeliveryPlan;
```

## Regras

1. `after` explícito vence tudo: `Copy` → copia; `Edit` → edita; `CopyEdit` → os dois.
2. Sem `after`, `Quick` → copia e não edita (independe de `auto_copy`).
3. Sem `after`, `Window` → edita; copia somente se `auto_copy`.
4. `history` e `auto_save` seguem as preferências, mas `private` desliga os dois.
5. Se nada restar (sem copiar, editar, histórico nem salvar), `edit = true`: nunca descartar
   a captura em silêncio.
6. `notify` só quando a preferência está ligada e o editor não vai abrir.

## Teste no GNOME Wayland (2026-12-19)

Feito pelo usuário com a cópia instalada: capturar pelo atalho, abrir o editor pela notificação,
copiar a imagem, copiar um texto em outro aplicativo, fechar o editor e colar. **Saiu o texto**:
o editor não publica mais a imagem de novo ao fechar (commit `248b5bd`).

Ainda sem teste real: GNOME sem XWayland, X11 e Windows.
