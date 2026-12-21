//! Módulo: `lx_snip_core`
//! Objetivos: Fornecer a biblioteca central do `lx-snippingtool` (contratos de captura, política de entrega,
//! geometria de seleção, configuração e preferências da Fase 2, intenção de lançamento a partir da
//! CLI, histórico em disco, cena de anotações, exportação destrutiva, importação limitada de imagens,
//! estado da tela inicial, internacionalização e coordenador de captura, traits de plataforma, plano puro
//! de salvamento de capturas, atalhos globais e telemetria).
//! Principais itens: `capture`, `config`, `delivery`, `export`, `flow`, `geometry`, `home`, `i18n`, `import`, `launch`,
//! `desktop`, `platform`, `prefs_form`, `save_plan`, `scene`, `settings`, `shortcuts`, `storage` e `telemetry`.
//! Última alteração: 2026-12-21

#![warn(missing_docs)]

pub mod capture;
pub mod config;
pub mod delivery;
pub mod desktop;
pub mod export;
pub mod flow;
pub mod geometry;
pub mod home;
pub mod i18n;
pub mod import;
pub mod launch;
pub mod platform;
pub mod prefs_form;
pub mod save_plan;
pub mod scene;
pub mod settings;
pub mod shortcuts;
pub mod storage;
pub mod telemetry;
