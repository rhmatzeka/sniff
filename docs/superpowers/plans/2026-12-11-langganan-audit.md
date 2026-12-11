# Langganan audit mendalam Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Audit mendalam jadi langganan 30 hari (Rp49.000 / 3 USDC) dengan lencana yang kedaluwarsa.
**Architecture:** Kolom `orders.aktif_sampai` diisi saat lunas; rapor membaca masa aktif terakhir agent.
**Tech Stack:** Rust axum + sqlx SQLite + askama, Astro.
**Spec:** docs/superpowers/specs/2026-12-11-langganan-audit-design.md

## Global Constraints
- MASA_AKTIF = 30 hari; harga bawaan Rp49.000 dan "3.00" USDC.
- Teks baru harus punya terjemahan EN (server en.json/bahasa.rs, web en.json); jangan cargo fmt.

## Review Focus
- Perpanjang saat masih aktif: sisa hari tidak hangus, cek ulang tidak dobel (tes store).
- Pesanan lama (Rp5.000) yang sudah lunas tetap punya masa aktif lewat migrasi.
- Lencana kedaluwarsa tidak boleh tetap tampil "Terverifikasi" (tes render).

### Task 1: Masa aktif di store
**Files:** server/migrations/0011_langganan.sql, server/src/store.rs
**Produces:** `MASA_AKTIF`, `Store::aktif_sampai(target_id) -> Result<Option<DateTime<Utc>>>`,
`Store::order_aktif_sampai(order_id) -> Result<Option<DateTime<Utc>>>`; `buat_job_deep` mengisi
aktif_sampai = max(now, aktif lama) + 30 hari, pantau_sisa = hari tersisa / 7, hentikan pantau pesanan lain.
- [ ] Tes `langganan_baru_aktif_30_hari_dan_dicek_ulang_4_kali`, `perpanjang_lebih_awal_menambah_sisa_hari_tanpa_pantau_dobel`
- [ ] Implementasi, tes lulus, commit

### Task 2: Rapor
**Files:** server/src/render.rs, server/src/api.rs, server/templates/report.html, server/src/bahasa.rs, server/i18n/en.json
**Consumes:** `aktif_sampai`. `render_report_lengkap(.., pantau, aktif_sampai: Option<DateTime<Utc>>)`.
- [ ] Tes `lencana_aktif_menyebut_tanggal`, `lencana_kedaluwarsa_tidak_terverifikasi_dan_ada_tombol_perpanjang`
- [ ] Implementasi, tes lulus, commit

### Task 3: Harga, /daftar, teks
**Files:** server/src/owner.rs, server/src/x402.rs, server/src/api.rs (status `aktifSampai`), web/src/pages/daftar.astro,
web/src/scripts/daftar.ts (`?link=` mengisi kotak), web/src/layouts/Base.astro, web/src/i18n/en.json, README.md, docs/x402.md
- [ ] Ubah, build web lulus, cargo test lulus, commit
