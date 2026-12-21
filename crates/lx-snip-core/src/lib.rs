//! Módulo: `lx_snip_core`
//! Objetivos: Fornecer a biblioteca central do `lx-snippingtool` (contratos de captura, política de entrega,
//! geometria de seleção, configuração e preferências da Fase 2, intenção de lançamento a partir da
//! CLI, histórico em disco, cena de anotações, exportação destrutiva, coordenador de captura,
//! traits de plataforma e telemetria).
//! Principais itens: `capture`, `config`, `delivery`, `export`, `flow`, `geometry`, `launch`, `platform`,
//! `scene`, `settings`, `storage` e `telemetry`.
//! Última alteração: 2026-12-21

#![warn(missing_docs)]

pub mod capture;
pub mod config;
pub mod delivery;
pub mod export;
pub mod flow;
pub mod geometry;
pub mod launch;
pub mod platform;
pub mod scene;
pub mod settings;
pub mod storage;
pub mod telemetry;
