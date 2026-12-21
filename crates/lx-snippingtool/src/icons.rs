//! Módulo: `icons`
//! Objetivos: Fornecer ícones vetoriais SVG inspirados no Windows 11 e utilitários de renderização tintada no `iced`.
//! Principais itens: constantes `ICON_*` e função `icon`.
//! Última alteração: 2026-12-21

use iced::widget::svg;
use iced::{Color, Length};

pub const ICON_RECT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4"><rect x="2.5" y="3.5" width="11" height="9" rx="1.2"/></svg>"#;
pub const ICON_FREEFORM: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"><path d="M4.5 4C2.5 5 2.5 9.5 4.8 11.2C7 12.8 11.5 13 13 10.5C14.2 8.5 12 6.5 10.2 5.2C8.5 4 6.5 3 4.5 4Z"/></svg>"#;
pub const ICON_WINDOW: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4"><rect x="2" y="3" width="12" height="10" rx="1.2"/><path d="M2 6h12"/></svg>"#;
pub const ICON_FULLSCREEN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"><path d="M2.5 5.5V3h2.5M11 3h2.5v2.5M13.5 10.5V13H11M5 13H2.5v-2.5"/></svg>"#;
pub const ICON_DELAY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"><circle cx="8" cy="8.5" r="5.2"/><path d="M8 5.8V8.8L10 10M6.5 1.8h3"/></svg>"#;
pub const ICON_BACK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M9.5 3.5L5 8l4.5 4.5M5.5 8h7.5"/></svg>"#;
pub const ICON_CHEVRON_DOWN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M4 6l4 4 4-4"/></svg>"#;
pub const ICON_CLOSE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><path d="M4 4l8 8M12 4l-8 8"/></svg>"#;

pub const ICON_PEN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"><path d="M11.5 2.5l2 2L5.5 12.5l-3 .7.7-3 8.3-7.7z"/></svg>"#;
pub const ICON_HIGHLIGHTER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"><path d="M10.5 2.5l3 3-6.5 6.5-3.5.5.5-3.5 6.5-6.5zM2.5 14h11"/></svg>"#;
pub const ICON_SPRAY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="6.5" width="6" height="7" rx="1"/><path d="M4.8 6.5V4.5h2.4v2M6 3v1.5M9 5l1.5-.8M10.5 6.5h1.5M9 8l1.5.8"/><circle cx="13" cy="3.5" r="0.7" fill="currentColor" stroke="none"/><circle cx="13.8" cy="6.5" r="0.7" fill="currentColor" stroke="none"/><circle cx="13" cy="9.5" r="0.7" fill="currentColor" stroke="none"/></svg>"#;
pub const ICON_ERASER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"><path d="M7 13.5h6.5M3.2 9.5l5.3-5.3a1.5 1.5 0 012.1 0l2.2 2.2a1.5 1.5 0 010 2.1L8.5 12.8a1.5 1.5 0 01-2.1 0L3.2 9.6a1.5 1.5 0 010-2.1z"/></svg>"#;
pub const ICON_LINE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M3 13L13 3"/></svg>"#;
pub const ICON_CURVE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><path d="M2.5 12.5C2.5 6.5 13.5 9.5 13.5 3.5"/><circle cx="2.5" cy="12.5" r="1.2" fill="currentColor" stroke="none"/><circle cx="13.5" cy="3.5" r="1.2" fill="currentColor" stroke="none"/></svg>"#;
pub const ICON_LINE_SOLID: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M2.5 8h11"/></svg>"#;
pub const ICON_LINE_DOTTED: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="currentColor"><circle cx="3" cy="8" r="1.15"/><circle cx="6.3" cy="8" r="1.15"/><circle cx="9.7" cy="8" r="1.15"/><circle cx="13" cy="8" r="1.15"/></svg>"#;
pub const ICON_LINE_DASHED: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M2 8h3M6.5 8h3M11 8h3"/></svg>"#;
pub const ICON_ELLIPSE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4"><circle cx="8" cy="8" r="5.2"/><ellipse cx="8" cy="8" rx="5.2" ry="2.1" stroke-opacity="0.55"/></svg>"#;
pub const ICON_ARROW: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M3 13L13 3M7.5 3H13v5.5"/></svg>"#;
pub const ICON_DOUBLE_ARROW: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round"><path d="M3 13L13 3M9 3h4v4M7 13H3V9"/></svg>"#;
pub const ICON_REDACT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="currentColor"><rect x="2" y="3.5" width="12" height="9" rx="1.8" fill-opacity="0.28"/><rect x="3.2" y="4.7" width="9.6" height="6.6" rx="1.1"/></svg>"#;
pub const ICON_CROP: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"><path d="M4.5 2v9.5H14M2 4.5h9.5V14"/></svg>"#;
pub const ICON_UNDO: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"><path d="M5.5 4L2.5 7l3 3M3 7h6.5a3.5 3.5 0 110 7H7.5"/></svg>"#;
pub const ICON_REDO: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"><path d="M10.5 4l3 3-3 3M13 7H6.5a3.5 3.5 0 100 7H8.5"/></svg>"#;
pub const ICON_NEW: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M8 3v10M3 8h10"/></svg>"#;
pub const ICON_SAVE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"><path d="M3 2.5h8l2.5 2.5v8.5h-11v-11z"/><path d="M5.5 2.5v3.5h4.5V2.5M5 13.5v-4h6v4"/></svg>"#;
pub const ICON_COPY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"><rect x="5.5" y="5.5" width="8" height="8" rx="1.2"/><path d="M10.5 5.5V3.5a1 1 0 00-1-1h-6a1 1 0 00-1 1v6a1 1 0 001 1h2"/></svg>"#;
pub const ICON_HISTORY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"><path d="M2.8 8a5.2 5.2 0 101.2-3.4M2.5 2.8v2.4h2.4M8 5.5V8l2 1.2"/></svg>"#;
/// Ícone de engrenagem do botão "Ajustes" do editor.
pub const ICON_SETTINGS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4"><circle cx="8" cy="8" r="4.2"/><circle cx="8" cy="8" r="1.7"/><path stroke-width="2.2" d="M8 1.6v2.2M8 12.2v2.2M1.6 8h2.2M12.2 8h2.2M3.5 3.5l1.55 1.55M10.95 10.95l1.55 1.55M12.5 3.5l-1.55 1.55M5.05 10.95L3.5 12.5"/></svg>"#;
pub const ICON_THEME_SUN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"><circle cx="8" cy="8" r="3"/><path d="M8 1.8v1.6M8 12.6v1.6M1.8 8h1.6M12.6 8h1.6M3.6 3.6l1.1 1.1M11.3 11.3l1.1 1.1M12.4 3.6l-1.1 1.1M4.7 11.3l-1.1 1.1"/></svg>"#;
pub const ICON_THEME_MOON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"><path d="M12.8 10.2A5.2 5.2 0 015.8 3.2a5.2 5.2 0 107 7z"/></svg>"#;
pub const ICON_PALETTE_ADD: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><circle cx="8" cy="8" r="5.5" stroke-dasharray="2.2 1.8"/><path d="M8 5.5v5M5.5 8h5"/></svg>"#;
pub const ICON_RECORD: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"><rect x="2" y="4" width="8.5" height="8" rx="1.5"/><path d="M10.5 6.8l3.5-2v6.4l-3.5-2"/></svg>"#;
pub const ICON_STOP: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="currentColor"><rect x="3.5" y="3.5" width="9" height="9" rx="1.5"/></svg>"#;
pub const ICON_PAUSE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="currentColor"><rect x="3.5" y="3.5" width="3" height="9" rx="1"/><rect x="9.5" y="3.5" width="3" height="9" rx="1"/></svg>"#;
pub const ICON_PLAY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="currentColor"><path d="M4.5 3.2l8.5 4.8-8.5 4.8z"/></svg>"#;

/// Renderiza um ícone SVG monocromático colorido conforme o tema informado.
/// Input: `bytes` SVG estáticos, `size` em pixels lógicos e `color` RGB | Output: widget `svg::Svg`.
pub fn icon<'a>(bytes: &'static [u8], size: f32, color: Color) -> svg::Svg<'a> {
    svg::Svg::new(svg::Handle::from_memory(bytes))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
}
