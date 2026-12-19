//! Módulo: `lx_snip_core`
//! Objetivos: Fornecer a biblioteca central do `lx-snippingtool` (contratos de captura, política de entrega, geometria de seleção, configuração, histórico em disco, cena de anotações, exportação destrutiva, coordenador de captura, traits de plataforma e telemetria).
//! Principais itens: `capture`, `config`, `delivery`, `export`, `flow`, `geometry`, `platform`, `scene`,
//! `storage` e `telemetry`.
//! Última alteração: 2026-12-19

#![warn(missing_docs)]

pub mod capture;
pub mod config;
pub mod delivery;
pub mod export;
pub mod flow;
pub mod geometry;
pub mod platform;
pub mod scene;
pub mod storage;
pub mod telemetry;
