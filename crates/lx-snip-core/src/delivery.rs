//! Módulo: `delivery`
//! Objetivos: Traduzir a origem da captura e as preferências do usuário em uma política de entrega
//! pura (sem E/S), decidindo o que fazer com a imagem tirada: copiar, editar, notificar,
//! registrar no histórico ou salvar em disco.
//! Principais itens: `EntryPoint`, `AfterCapture` (com `Serialize`/`Deserialize`), `DeliveryRequest`,
//! `DeliveryPlan` e `resolve`.
//! Última alteração: 2026-12-19

use serde::{Deserialize, Serialize};

/// Indica a origem que disparou a captura e define o comportamento padrão de entrega.
/// Armazena: variantes `Window` (padrão) e `Quick` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EntryPoint {
    /// Captura iniciada pela janela/portal: o fluxo padrão abre o editor.
    #[default]
    Window,
    /// Captura rápida (ex.: atalho direto): a imagem vai direto para a área de transferência.
    Quick,
}

/// Representa a escolha explícita do usuário sobre o que fazer após a captura.
/// Armazena: variantes `Copy`, `Edit` e `CopyEdit` | Principais métodos: nenhum (tipo de dados).
/// Serializa em TOML com `rename_all = "kebab-case"` (`copy`, `edit` e `copy-edit`),
/// permitindo gravar e ler a preferência de destino no arquivo de configuração.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AfterCapture {
    /// Copiar para a área de transferência e encerrar.
    Copy,
    /// Abrir o editor de anotações.
    Edit,
    /// Copiar para a área de transferência e abrir o editor de anotações.
    CopyEdit,
}

/// Descreve o pedido de entrega: origem da captura, escolha explícita e preferências do usuário.
/// Armazena: `origin`, `after`, `auto_copy`, `history`, `auto_save`, `notify` e `private` |
/// Principais métodos: `Default::default`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeliveryRequest {
    /// Origem que disparou a captura.
    pub origin: EntryPoint,
    /// Escolha explícita do usuário; quando presente, vence qualquer preferência.
    pub after: Option<AfterCapture>,
    /// Preferência de copiar a captura para a área de transferência.
    pub auto_copy: bool,
    /// Preferência de registrar a captura no histórico local.
    pub history: bool,
    /// Preferência de gravar a captura original em disco.
    pub auto_save: bool,
    /// Preferência de emitir notificação de desktop após a entrega.
    pub notify: bool,
    /// Modo privado: impede qualquer persistência local da captura.
    pub private: bool,
}

/// Plano de entrega resolvido, pronto para ser aplicado sem novas decisões.
/// Armazena: `copy`, `edit`, `notify`, `history` e `auto_save` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeliveryPlan {
    /// Copiar a captura para a área de transferência.
    pub copy: bool,
    /// Abrir o editor de anotações.
    pub edit: bool,
    /// Emitir notificação de desktop.
    pub notify: bool,
    /// Registrar a captura no histórico local.
    pub history: bool,
    /// Gravar a captura original em disco.
    pub auto_save: bool,
}

/// Resolve um pedido de entrega em um plano, sem qualquer E/S.
/// Input: `request` com origem, escolha explícita e preferências | Output: `DeliveryPlan` resolvido.
///
/// Regras aplicadas, em ordem:
/// 1. `after` explícito vence tudo (`Copy`, `Edit` e `CopyEdit`).
/// 2. Sem `after`, `EntryPoint::Quick` copia e não abre o editor.
/// 3. Sem `after`, `EntryPoint::Window` abre o editor e copia somente com `auto_copy`.
/// 4. `history` e `auto_save` seguem as preferências, exceto em modo `private`.
/// 5. Se nada mais restar, `edit` é ligado para nunca descartar a captura em silêncio.
/// 6. `notify` só é ligado com a preferência ativa e sem editor aberto.
pub fn resolve(request: DeliveryRequest) -> DeliveryPlan {
    let (copy, edit) = match request.after {
        Some(AfterCapture::Copy) => (true, false),
        Some(AfterCapture::Edit) => (false, true),
        Some(AfterCapture::CopyEdit) => (true, true),
        None => match request.origin {
            EntryPoint::Quick => (true, false),
            EntryPoint::Window => (request.auto_copy, true),
        },
    };

    let edit = edit || !(copy || request.history || request.auto_save);
    let history = request.history && !request.private;
    let auto_save = request.auto_save && !request.private;
    let notify = request.notify && !edit;

    DeliveryPlan {
        copy,
        edit,
        notify,
        history,
        auto_save,
    }
}
