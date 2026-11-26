// Calculadora de Hash - calcula MD5 / SHA-1 / SHA-256 / SHA-512 de vários arquivos,
// salva o resultado em um .txt ao lado de cada arquivo e compara os hashes entre si.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod fileinfo;
mod report;

use eframe::egui;
use sha2::Digest;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Limite máximo de processos simultâneos permitido na interface
const MAX_WORKERS: usize = 64;

fn default_workers() -> usize {
    thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 4)
}

// ---------------------------------------------------------------------------
// Algoritmos
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Algo {
    Md5,
    Sha1,
    Sha256,
    Sha512,
}

impl Algo {
    const ALL: [Algo; 4] = [Algo::Md5, Algo::Sha1, Algo::Sha256, Algo::Sha512];

    fn name(self) -> &'static str {
        match self {
            Algo::Md5 => "MD5",
            Algo::Sha1 => "SHA-1",
            Algo::Sha256 => "SHA-256",
            Algo::Sha512 => "SHA-512",
        }
    }

    fn ext(self) -> &'static str {
        match self {
            Algo::Md5 => "md5",
            Algo::Sha1 => "sha1",
            Algo::Sha256 => "sha256",
            Algo::Sha512 => "sha512",
        }
    }
}

fn hash_with<D: Digest>(path: &Path, mut progress: impl FnMut(f32)) -> io::Result<String> {
    let mut file = File::open(path)?;
    let total = file.metadata().map(|m| m.len()).unwrap_or(0).max(1);
    let mut hasher = D::new();
    let mut buf = vec![0u8; 1024 * 1024];
    let mut read_total: u64 = 0;
    let mut last_pct = 0u32;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        read_total += n as u64;
        let pct = ((read_total as f64 / total as f64) * 100.0) as u32;
        if pct != last_pct {
            last_pct = pct;
            progress(pct as f32 / 100.0);
        }
    }
    Ok(hex::encode(hasher.finalize()))
}

fn hash_file(path: &Path, algo: Algo, progress: impl FnMut(f32)) -> io::Result<String> {
    match algo {
        Algo::Md5 => hash_with::<md5::Md5>(path, progress),
        Algo::Sha1 => hash_with::<sha1::Sha1>(path, progress),
        Algo::Sha256 => hash_with::<sha2::Sha256>(path, progress),
        Algo::Sha512 => hash_with::<sha2::Sha512>(path, progress),
    }
}

/// Caminho do .txt: mesma pasta, "<nome do arquivo>.<algo>.txt"
fn txt_path(path: &Path, algo: Algo) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "arquivo".into());
    path.with_file_name(format!("{name}.{}.txt", algo.ext()))
}

struct Outcome {
    hash: String,
    txt: Option<PathBuf>,
    /// Some(true/false) se já existia um .txt anterior e ele confere / não confere
    previous_match: Option<bool>,
    txt_error: Option<String>,
}

fn process(path: &Path, algo: Algo, save: bool, progress: impl FnMut(f32)) -> Result<Outcome, String> {
    let hash = hash_file(path, algo, progress).map_err(|e| fileinfo::io_error_text(&e))?;
    let txt = txt_path(path, algo);

    // Confere com o .txt salvo anteriormente (antes de sobrescrever)
    let previous_match = fs::read_to_string(&txt).ok().and_then(|s| {
        s.split_whitespace()
            .next()
            .map(|old| old.eq_ignore_ascii_case(&hash))
    });

    let mut out = Outcome { hash, txt: None, previous_match, txt_error: None };
    if save {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        // Formato compatível com sha256sum / md5sum:  <hash> *<arquivo>
        let content = format!("{} *{}\n", out.hash, name);
        match fs::write(&txt, content) {
            Ok(()) => out.txt = Some(txt),
            Err(e) => out.txt_error = Some(fileinfo::io_error_text(&e)),
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Estado da aplicação
// ---------------------------------------------------------------------------

enum Status {
    Pending,
    Queued,
    Running(f32),
    Done,
    Error(String),
}

struct Entry {
    path: PathBuf,
    size: u64,
    hash: Option<String>,
    status: Status,
    /// tempo gasto no cálculo (hash + .txt); None = ainda não calculado
    elapsed: Option<Duration>,
    note: String,
    compare: String,
    group: Option<usize>,
}

enum Msg {
    Progress(usize, f32),
    /// item, resultado e tempo gasto
    Done(usize, Result<Outcome, String>, Duration),
    Finished,
}

struct App {
    entries: Vec<Entry>,
    algo: Algo,
    save_txt: bool,
    rx: Option<Receiver<Msg>>,
    compare_after: bool,
    message: String,
    /// Quantidade de arquivos processados ao mesmo tempo
    workers: usize,
    active_workers: usize,
    jobs_total: usize,
    jobs_done: usize,
    /// Linha selecionada na lista (mostrada na faixa de detalhes)
    selected: Option<usize>,
    /// Detalhes do arquivo selecionado, lidos uma vez por seleção
    details: Option<SelectedDetails>,
    /// Janela "Sobre" aberta
    show_about: bool,
    /// Documento legal aberto a partir da janela "Sobre"
    doc_view: Option<LegalDoc>,
    /// Resultado da última comparação (para o relatório)
    compare_summary: Option<String>,
}

struct SelectedDetails {
    path: PathBuf,
    info: fileinfo::FileDetails,
    icon: Option<egui::TextureHandle>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            algo: Algo::Sha256,
            save_txt: true,
            rx: None,
            workers: default_workers(),
            active_workers: 0,
            jobs_total: 0,
            jobs_done: 0,
            selected: None,
            details: None,
            show_about: false,
            doc_view: None,
            compare_summary: None,
            compare_after: false,
            message: "Adicione arquivos pelo botão ou arrastando-os para a janela.".into(),
        }
    }
}

const GROUP_COLORS: [egui::Color32; 6] = [
    egui::Color32::from_rgb(46, 160, 67),
    egui::Color32::from_rgb(56, 132, 230),
    egui::Color32::from_rgb(210, 140, 30),
    egui::Color32::from_rgb(170, 80, 200),
    egui::Color32::from_rgb(20, 160, 160),
    egui::Color32::from_rgb(200, 70, 120),
];

fn fmt_size(b: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 { format!("{b} B") } else { format!("{v:.2} {}", U[i]) }
}

/// Tempo gasto: "15 ms", "4.21 s", "2 min 05 s", "1 h 02 min"
fn fmt_elapsed(d: Duration) -> String {
    let ms = d.as_millis();
    if ms < 1000 {
        return format!("{ms} ms");
    }
    if ms < 60_000 {
        let cent = (ms + 5) / 10;
        return format!("{}.{:02} s", cent / 100, cent % 100);
    }
    let s = ms / 1000;
    if s < 3600 {
        format!("{} min {:02} s", s / 60, s % 60)
    } else {
        format!("{} h {:02} min", s / 3600, s / 60 % 60)
    }
}

/// Quantidade com singular/plural correto: qtd(1, "arquivo", "arquivos") -> "1 arquivo"
fn qtd(n: usize, singular: &str, plural: &str) -> String {
    format!("{n} {}", if n == 1 { singular } else { plural })
}

impl App {
    fn busy(&self) -> bool {
        self.rx.is_some()
    }

    fn add_paths(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        let mut added = 0;
        let mut skipped = 0;
        for p in paths {
            if !p.is_file() || self.entries.iter().any(|e| e.path == p) {
                skipped += 1;
                continue;
            }
            let size = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            self.entries.push(Entry {
                path: p,
                size,
                hash: None,
                status: Status::Pending,
                elapsed: None,
                note: String::new(),
                compare: String::new(),
                group: None,
            });
            added += 1;
        }
        if self.selected.is_none() && !self.entries.is_empty() {
            self.selected = Some(0);
        }
        self.clear_compare();
        let mut msg = format!(
            "{} {}. Total na lista: {}.",
            qtd(added, "arquivo", "arquivos"),
            if added == 1 { "adicionado" } else { "adicionados" },
            qtd(self.entries.len(), "arquivo", "arquivos")
        );
        if skipped > 0 {
            msg.push_str(&format!(
                " {} ignorado{} (já na lista ou não é arquivo).",
                qtd(skipped, "item", "itens"),
                if skipped == 1 { "" } else { "s" }
            ));
        }
        self.message = msg;
    }

    fn clear_compare(&mut self) {
        self.compare_summary = None;
        for e in &mut self.entries {
            e.compare.clear();
            e.group = None;
        }
    }

    fn reset_hashes(&mut self) {
        for e in &mut self.entries {
            e.hash = None;
            e.status = Status::Pending;
            e.elapsed = None;
            e.note.clear();
        }
        self.clear_compare();
    }

    /// `force = true` recalcula todos os arquivos (e confere com o .txt anterior);
    /// `force = false` calcula apenas os que ainda não têm hash.
    fn start_calc(&mut self, ctx: &egui::Context, force: bool) {
        if force {
            self.reset_hashes();
        }
        let jobs: Vec<(usize, PathBuf)> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.hash.is_none())
            .map(|(i, e)| (i, e.path.clone()))
            .collect();

        if jobs.is_empty() {
            if self.compare_after {
                self.compare_after = false;
                self.compare();
            } else {
                self.message = "Nenhum arquivo na lista.".into();
            }
            return;
        }

        for (i, _) in &jobs {
            self.entries[*i].status = Status::Queued;
            self.entries[*i].elapsed = None;
            self.entries[*i].note.clear();
        }
        let n_workers = self.workers.clamp(1, MAX_WORKERS).min(jobs.len());
        self.jobs_total = jobs.len();
        self.jobs_done = 0;
        self.active_workers = n_workers;
        self.message = self.progress_message();

        // Fila compartilhada: cada processo pega o próximo arquivo livre
        let queue = Arc::new(Mutex::new(VecDeque::from(jobs)));
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let algo = self.algo;
        let save = self.save_txt;

        for _ in 0..n_workers {
            let queue = Arc::clone(&queue);
            let tx = tx.clone();
            let ctx = ctx.clone();
            thread::spawn(move || {
                loop {
                    let job = queue.lock().ok().and_then(|mut q| q.pop_front());
                    let Some((i, path)) = job else { break };
                    let _ = tx.send(Msg::Progress(i, 0.0));
                    let t0 = Instant::now();
                    let r = process(&path, algo, save, |p| {
                        let _ = tx.send(Msg::Progress(i, p));
                        ctx.request_repaint();
                    });
                    let _ = tx.send(Msg::Done(i, r, t0.elapsed()));
                    ctx.request_repaint();
                }
                let _ = tx.send(Msg::Finished);
                ctx.request_repaint();
            });
        }
    }

    fn progress_message(&self) -> String {
        format!(
            "Calculando {}: {} de {} concluídos ({}).",
            self.algo.name(),
            self.jobs_done,
            qtd(self.jobs_total, "arquivo", "arquivos"),
            qtd(self.active_workers, "processo simultâneo", "processos simultâneos")
        )
    }

    fn poll_worker(&mut self) {
        let Some(rx) = &self.rx else { return };
        let msgs: Vec<Msg> = rx.try_iter().collect();
        for m in msgs {
            match m {
                Msg::Progress(i, p) => {
                    if let Some(e) = self.entries.get_mut(i) {
                        e.status = Status::Running(p);
                    }
                }
                Msg::Done(i, r, elapsed) => {
                    self.jobs_done += 1;
                    self.message = self.progress_message();
                    let Some(e) = self.entries.get_mut(i) else { continue };
                    e.elapsed = Some(elapsed);
                    match r {
                        Ok(o) => {
                            let mut notes = Vec::new();
                            match o.previous_match {
                                Some(true) => notes.push("Confere com o .txt anterior.".to_string()),
                                Some(false) => notes.push("ATENÇÃO: difere do .txt anterior!".to_string()),
                                None => {}
                            }
                            if let Some(t) = &o.txt {
                                let n = t.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                                notes.push(format!("Salvo em {n}."));
                            }
                            if let Some(err) = o.txt_error {
                                notes.push(format!("Erro ao salvar o .txt: {err}."));
                            }
                            e.hash = Some(o.hash);
                            e.status = Status::Done;
                            e.note = notes.join(" ");
                            // datas de acesso podem ter mudado: relê os detalhes
                            if self.selected == Some(i) {
                                self.details = None;
                            }
                        }
                        Err(err) => {
                            e.note = format!("Erro ao ler o arquivo: {err}.");
                            e.status = Status::Error(err);
                        }
                    }
                }
                Msg::Finished => {
                    // Cada processo envia Finished; só termina quando todos acabarem
                    self.active_workers = self.active_workers.saturating_sub(1);
                    if self.active_workers > 0 {
                        continue;
                    }
                    self.rx = None;
                    let errors = self.entries.iter().filter(|e| matches!(e.status, Status::Error(_))).count();
                    self.message = format!(
                        "Cálculo {} concluído: {}.",
                        self.algo.name(),
                        qtd(self.jobs_done, "arquivo", "arquivos")
                    );
                    if errors > 0 {
                        self.message.push_str(&format!(
                            " {} com erro (veja a coluna Observação).",
                            qtd(errors, "arquivo", "arquivos")
                        ));
                    }
                    if self.compare_after {
                        self.compare_after = false;
                        self.compare();
                    }
                }
            }
        }
    }

    fn compare(&mut self) {
        self.clear_compare();
        let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, e) in self.entries.iter().enumerate() {
            if let Some(h) = &e.hash {
                groups.entry(h.clone()).or_default().push(i);
            }
        }
        let hashed: usize = groups.values().map(|g| g.len()).sum();
        let errors = self.entries.len() - hashed;
        let err_note = if errors > 0 {
            format!(" {} com erro não {} comparado{}.", qtd(errors, "arquivo", "arquivos"),
                if errors == 1 { "foi" } else { "foram" }, if errors == 1 { "" } else { "s" })
        } else {
            String::new()
        };
        if hashed < 2 {
            self.message = format!("São necessários pelo menos 2 arquivos com hash para comparar.{err_note}");
            return;
        }

        let mut gs: Vec<Vec<usize>> = groups.into_values().collect();
        gs.sort_by_key(|g| g[0]);
        let mut dup_groups = 0;
        for g in &gs {
            if g.len() > 1 {
                let gid = dup_groups;
                dup_groups += 1;
                for &i in g {
                    let others: Vec<String> =
                        g.iter().filter(|&&j| j != i).map(|j| format!("#{}", j + 1)).collect();
                    self.entries[i].compare = format!("= Igual a {}", others.join(", "));
                    self.entries[i].group = Some(gid);
                }
            } else {
                self.entries[g[0]].compare = "≠ Diferente dos demais".into();
            }
        }

        let algo = self.algo.name();
        let result = if gs.len() == 1 {
            format!("os {hashed} arquivos são iguais.")
        } else if dup_groups == 0 {
            format!("os {hashed} arquivos são diferentes entre si.")
        } else {
            let in_groups: usize = gs.iter().filter(|g| g.len() > 1).map(|g| g.len()).sum();
            let unique = gs.iter().filter(|g| g.len() == 1).count();
            format!(
                "{} com {} iguais e {} dos demais.",
                qtd(dup_groups, "grupo", "grupos"),
                qtd(in_groups, "arquivo", "arquivos"),
                qtd(unique, "arquivo diferente", "arquivos diferentes")
            )
        };
        self.message = format!("Comparação {algo}: {result}{err_note}");
        let mut c = result.chars();
        let cap: String = c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default();
        self.compare_summary = Some(format!("{cap}{err_note}"));
    }

    /// Monta os dados do relatório PDF a partir da lista atual
    fn build_report(&self) -> report::Report {
        let total = self.entries.len();
        let hashed = self.entries.iter().filter(|e| e.hash.is_some()).count();
        let errors = self.entries.iter().filter(|e| matches!(e.status, Status::Error(_))).count();
        let mut files_text = format!("{} na lista, {hashed} com hash calculado", qtd(total, "arquivo", "arquivos"));
        if errors > 0 {
            files_text.push_str(&format!(", {errors} com erro"));
        }
        files_text.push('.');
        let total_size: u64 = self.entries.iter().map(|e| e.size).sum();
        let summary = vec![
            ("Algoritmo:".to_string(), self.algo.name().to_string()),
            ("Arquivos:".to_string(), files_text),
            ("Tamanho total:".to_string(), format!("{} ({} bytes)", fmt_size(total_size), fileinfo::thousands(total_size))),
            ("Comparação:".to_string(), self.compare_summary.clone().unwrap_or_else(|| "Não realizada.".into())),
        ];
        let files = self
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let info = fileinfo::read_details(&e.path);
                let txt = txt_path(&e.path, self.algo);
                let txt_name = txt.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                report::ReportFile {
                    index: i + 1,
                    size_text: format!("{} ({} bytes)", fmt_size(info.size), fileinfo::thousands(info.size)),
                    icon: fileinfo::icon_rgba(&e.path).map(|(w, h, rgba)| report::Icon { w, h, rgba }),
                    info,
                    status: status_text(&e.status),
                    elapsed: e.elapsed.map(fmt_elapsed),
                    hash: e.hash.clone(),
                    compare: e.compare.trim_start_matches(['=', '≠', ' ']).to_string(),
                    compare_color: e.group.map(|g| {
                        let c = GROUP_COLORS[g % GROUP_COLORS.len()];
                        (c.r(), c.g(), c.b())
                    }),
                    note: e.note.clone(),
                    note_alert: e.note.starts_with("ATENÇÃO") || e.note.contains("Erro"),
                    txt: if txt.is_file() { txt_name } else { format!("{txt_name} (não existe)") },
                }
            })
            .collect();
        report::Report {
            app_name: "Calculadora de Hash".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            algo: self.algo.name().into(),
            generated: chrono::Local::now().format("%d/%m/%Y %H:%M:%S").to_string(),
            app_icon: report::Icon { w: 128, h: 128, rgba: hash_icon_rgba(128) },
            summary,
            files,
        }
    }

    /// Botão "Imprimir": gera o relatório PDF, salva e abre no leitor de PDF padrão
    fn print_report(&mut self) {
        let name = format!("Relatorio de hash {}.pdf", chrono::Local::now().format("%Y-%m-%d %H-%M-%S"));
        let mut dlg = rfd::FileDialog::new()
            .set_title("Salvar relatório PDF")
            .add_filter("Documento PDF", &["pdf"])
            .set_file_name(name);
        if let Some(dir) = self.entries.first().and_then(|e| e.path.parent()) {
            dlg = dlg.set_directory(dir);
        }
        let Some(mut out) = dlg.save_file() else {
            self.message = "Impressão cancelada.".into();
            return;
        };
        if !out.extension().map(|e| e.eq_ignore_ascii_case("pdf")).unwrap_or(false) {
            out.as_mut_os_string().push(".pdf");
        }
        match fs::write(&out, report::build_pdf(&self.build_report())) {
            Ok(()) => {
                let _ = std::process::Command::new("explorer").arg(&out).spawn();
                self.message = format!("Relatório salvo em {} e aberto para impressão.", out.display());
            }
            Err(e) => self.message = format!("Erro ao salvar o relatório: {}.", fileinfo::io_error_text(&e)),
        }
    }
}

fn status_text(s: &Status) -> String {
    match s {
        Status::Pending => "Pendente".to_string(),
        Status::Queued => "Na fila".to_string(),
        Status::Running(p) => format!("Calculando ({:.0}%)", p * 100.0),
        Status::Done => "Concluído".to_string(),
        Status::Error(err) => format!("Erro: {err}"),
    }
}

// ---------------------------------------------------------------------------
// Interface
// ---------------------------------------------------------------------------

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker();

        // Arrastar e soltar arquivos na janela
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() && !self.busy() {
            self.add_paths(dropped);
        }

        let busy = self.busy();

        // Faixa de título com ícone e instruções básicas
        let banner_fill = if ctx.style().visuals.dark_mode {
            egui::Color32::from_rgb(28, 42, 64)
        } else {
            egui::Color32::from_rgb(228, 238, 252)
        };
        egui::TopBottomPanel::top("banner")
            .frame(egui::Frame::none().fill(banner_fill).inner_margin(egui::Margin::symmetric(14.0, 10.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    draw_hash_icon(ui, 56.0);
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("Calculadora de Hash").size(22.0).strong().color(ACCENT));
                        ui.add_space(2.0);
                        let step = |ui: &mut egui::Ui, n: &str, bold: &str, rest: &str| {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                ui.label(egui::RichText::new(n).strong().color(ACCENT));
                                ui.label(egui::RichText::new(bold).strong());
                                ui.label(rest);
                            });
                        };
                        step(ui, "1.", "Adicionar arquivos", "— pelo botão ou arrastando os arquivos para esta janela.");
                        step(ui, "2.", "Algoritmo e Processos simultâneos", "— escolha o tipo de hash e quantos arquivos calcular ao mesmo tempo.");
                        step(ui, "3.", "Calcular hash", "— gera o hash e salva <arquivo>.<algoritmo>.txt na pasta do arquivo (e confere com o .txt anterior).");
                        step(ui, "4.", "Comparar hashes", "— arquivos iguais ficam com a mesma cor; 📋 copia o hash.");
                        step(ui, "5.", "Imprimir relatório", "— gera um PDF com as informações e o hash de cada arquivo.");
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        if ui.button("ℹ Sobre").on_hover_text("Informações sobre o programa").clicked() {
                            self.show_about = true;
                        }
                    });
                });
            });

        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    if ui.button("➕ Adicionar arquivos").clicked() {
                        if let Some(files) = rfd::FileDialog::new().set_title("Selecione os arquivos").pick_files() {
                            self.add_paths(files);
                        }
                    }
                    if ui.button("🗑 Limpar lista").clicked() {
                        self.entries.clear();
                        self.selected = None;
                        self.details = None;
                        self.message = "Lista limpa.".into();
                    }

                    ui.separator();
                    ui.label("Algoritmo:");
                    let before = self.algo;
                    egui::ComboBox::from_id_salt("algo")
                        .selected_text(self.algo.name())
                        .show_ui(ui, |ui| {
                            for a in Algo::ALL {
                                ui.selectable_value(&mut self.algo, a, a.name());
                            }
                        });
                    if self.algo != before {
                        self.reset_hashes();
                        self.message = format!("Algoritmo alterado para {}.", self.algo.name());
                    }
                    ui.checkbox(&mut self.save_txt, "Salvar .txt na pasta do arquivo");

                    ui.separator();
                    ui.label("Processos simultâneos:");
                    ui.add(egui::DragValue::new(&mut self.workers).range(1..=MAX_WORKERS).speed(0.1))
                        .on_hover_text(format!(
                            "Quantos arquivos são calculados ao mesmo tempo (1 a {MAX_WORKERS}).\n\
                             Este computador tem {} núcleo(s) lógico(s).\n\
                             Em HD mecânico, valores altos podem deixar o cálculo mais lento.",
                            thread::available_parallelism().map(|n| n.get()).unwrap_or(1)
                        ));

                    ui.separator();
                    if ui.button("⚙ Calcular hash").clicked() {
                        self.compare_after = false;
                        self.start_calc(ctx, true);
                    }
                    if ui.button("⇄ Comparar hashes").clicked() {
                        self.compare_after = true;
                        self.start_calc(ctx, false);
                    }
                    ui.separator();
                    if ui
                        .add_enabled(!self.entries.is_empty(), egui::Button::new("🖶 Imprimir relatório"))
                        .on_hover_text("Gera um relatório PDF com as informações e o hash dos arquivos e o abre para impressão.")
                        .clicked()
                    {
                        self.print_report();
                    }
                });
                if busy {
                    ui.spinner();
                }
            });
            ui.add_space(6.0);
        });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.label(egui::RichText::new(&self.message).strong());
            ui.add_space(4.0);
        });

        self.details_panel(ctx);
        self.about_window(ctx);
        self.legal_doc_window(ctx);

        egui::CentralPanel::default().show(ctx, |ui| {
            if self.entries.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(egui::RichText::new("Arraste arquivos aqui ou clique em \"Adicionar arquivos\"").size(18.0).weak());
                });
                return;
            }

            let mut remove: Option<usize> = None;
            let mut copy: Option<String> = None;

            let mut select: Option<usize> = None;
            // linha 0 é o cabeçalho; a entrada i está na linha i + 1
            let sel_row = self.selected.map(|i| i + 1);
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                egui::Grid::new("files")
                    .spacing([12.0, 6.0])
                    .with_row_color(move |row, style| {
                        if Some(row) == sel_row {
                            Some(style.visuals.selection.bg_fill.gamma_multiply(0.35))
                        } else if row % 2 == 1 {
                            Some(style.visuals.faint_bg_color)
                        } else {
                            None
                        }
                    })
                    .show(ui, |ui| {
                    let hash_title = format!("Hash ({})", self.algo.name());
                    for h in ["#", "Arquivo", "Tamanho", "Situação", "Tempo", hash_title.as_str(), "Comparação", "Observação", ""] {
                        ui.label(egui::RichText::new(h).strong());
                    }
                    ui.end_row();

                    for (i, e) in self.entries.iter().enumerate() {
                        let is_sel = self.selected == Some(i);
                        if ui.selectable_label(is_sel, format!("{}", i + 1)).clicked() {
                            select = Some(i);
                        }

                        let name = e.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        if ui
                            .selectable_label(is_sel, name)
                            .on_hover_text(format!("{}\nClique para ver os detalhes abaixo.", e.path.display()))
                            .clicked()
                        {
                            select = Some(i);
                        }
                        ui.label(fmt_size(e.size));

                        match &e.status {
                            Status::Pending => {
                                ui.label(egui::RichText::new("Pendente").weak());
                            }
                            Status::Queued => {
                                ui.label("⏳ Na fila");
                            }
                            Status::Running(p) => {
                                ui.add(egui::ProgressBar::new(*p).desired_width(110.0).show_percentage());
                            }
                            Status::Done => {
                                ui.colored_label(egui::Color32::from_rgb(46, 160, 67), "✔ Concluído");
                            }
                            Status::Error(err) => {
                                ui.colored_label(egui::Color32::from_rgb(220, 60, 60), "✖ Erro").on_hover_text(err);
                            }
                        }

                        match e.elapsed {
                            Some(d) => {
                                ui.label(fmt_elapsed(d));
                            }
                            None => {
                                ui.label(egui::RichText::new("—").weak());
                            }
                        }

                        let color = e.group.map(|g| GROUP_COLORS[g % GROUP_COLORS.len()]);
                        match &e.hash {
                            Some(h) => {
                                ui.horizontal(|ui| {
                                    let mut t = egui::RichText::new(h).monospace();
                                    if let Some(c) = color {
                                        t = t.color(c);
                                    }
                                    ui.add(egui::Label::new(t).selectable(true));
                                    if ui.small_button("📋").on_hover_text("Copiar hash").clicked() {
                                        copy = Some(h.clone());
                                    }
                                });
                            }
                            None => {
                                ui.label("—");
                            }
                        }

                        let mut c = egui::RichText::new(&e.compare);
                        if let Some(col) = color {
                            c = c.color(col).strong();
                        }
                        ui.label(c);

                        let note = egui::RichText::new(&e.note);
                        if e.note.starts_with("ATENÇÃO") || e.note.contains("Erro") {
                            ui.label(note.color(egui::Color32::from_rgb(220, 60, 60)).strong());
                        } else {
                            ui.label(note.weak());
                        }

                        if ui.add_enabled(!busy, egui::Button::new("✖").small()).on_hover_text("Remover da lista").clicked() {
                            remove = Some(i);
                        }
                        ui.end_row();
                    }
                });
            });

            if let Some(text) = copy {
                ctx.copy_text(text);
                self.message = "Hash copiado para a área de transferência.".into();
            }
            if let Some(i) = select {
                self.selected = Some(i);
            }
            if let Some(i) = remove {
                self.entries.remove(i);
                self.clear_compare();
                self.selected = match self.selected {
                    _ if self.entries.is_empty() => None,
                    Some(s) if s > i => Some(s - 1),
                    Some(s) if s == i => Some(i.min(self.entries.len() - 1)),
                    other => other,
                };
            }
        });
    }
}

impl App {
    /// Janela "Sobre" com nome, versão e recursos do programa
    fn about_window(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        // Com um documento aberto por cima, o Esc fecha só o documento.
        if self.doc_view.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.show_about = false;
            return;
        }
        let mut open = true;
        let mut close = false;
        let mut open_doc = None;
        egui::Window::new("Sobre")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.horizontal(|ui| {
                    draw_hash_icon(ui, 56.0);
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("Calculadora de Hash").size(20.0).strong().color(ACCENT));
                        ui.label(format!("Versão {}", env!("CARGO_PKG_VERSION")));
                    });
                });
                ui.add_space(8.0);
                ui.label("Calcula e compara o hash de vários arquivos ao mesmo tempo, salvando o resultado em um arquivo .txt na pasta de cada arquivo.");
                ui.add_space(8.0);
                egui::Grid::new("about_grid").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                    ui.label(egui::RichText::new("Algoritmos:").weak());
                    ui.label(Algo::ALL.map(|a| a.name()).join(", "));
                    ui.end_row();
                    ui.label(egui::RichText::new("Arquivo .txt:").weak());
                    ui.label("<hash> *<arquivo> (formato sha256sum / md5sum)");
                    ui.end_row();
                    ui.label(egui::RichText::new("Processamento:").weak());
                    ui.label(format!(
                        "Até {MAX_WORKERS} processos simultâneos ({} núcleos neste computador)",
                        thread::available_parallelism().map(|n| n.get()).unwrap_or(1)
                    ));
                    ui.end_row();
                    ui.label(egui::RichText::new("Desenvolvido em:").weak());
                    ui.label("Rust + egui");
                    ui.end_row();
                    ui.label(egui::RichText::new("Autor:").weak());
                    ui.label(APP_AUTHOR);
                    ui.end_row();
                    ui.label(egui::RichText::new("Licença:").weak());
                    ui.label("MIT — uso e redistribuição livres");
                    ui.end_row();
                });
                ui.add_space(8.0);
                ui.label(egui::RichText::new(APP_COPYRIGHT).small());
                ui.label(
                    egui::RichText::new(
                        "Fornecido \"como está\", sem garantia de qualquer tipo. \
                         Iniciativa pessoal do autor; não é produto oficial de órgão público.",
                    )
                    .small()
                    .weak(),
                );
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    let manual = manual_path();
                    if ui
                        .add_enabled(manual.is_some(), egui::Button::new("📘 Manual de Uso"))
                        .on_hover_text("Abre o Manual de Uso (PDF) no leitor padrão")
                        .on_disabled_hover_text("Manual de Uso.pdf não encontrado na pasta do programa")
                        .clicked()
                    {
                        if let Some(m) = manual {
                            let _ = std::process::Command::new("explorer").arg(&m).spawn();
                            self.message = "Manual de Uso aberto no leitor de PDF.".into();
                        }
                    }
                    if ui.button("📄 Licença").on_hover_text("Termos de uso deste programa (MIT)").clicked() {
                        open_doc = Some(LegalDoc::License);
                    }
                    if ui
                        .button("📦 Componentes de terceiros")
                        .on_hover_text("Bibliotecas de código aberto incluídas e suas licenças")
                        .clicked()
                    {
                        open_doc = Some(LegalDoc::ThirdParty);
                    }
                    if ui
                        .button("📋 Copiar informações")
                        .on_hover_text("Copia nome, versão e licença (útil para suporte)")
                        .clicked()
                    {
                        ctx.copy_text(about_text());
                        self.message = "Informações do programa copiadas para a área de transferência.".into();
                    }
                });
                ui.add_space(6.0);
                ui.vertical_centered(|ui| {
                    if ui.button("   Fechar   ").clicked() {
                        close = true;
                    }
                });
            });
        if open_doc.is_some() {
            self.doc_view = open_doc;
        }
        if !open || close {
            self.show_about = false;
            self.doc_view = None;
        }
    }

    /// Visualizador da licença ou dos avisos de terceiros (texto embutido no executável)
    fn legal_doc_window(&mut self, ctx: &egui::Context) {
        let Some(doc) = self.doc_view else { return };
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.doc_view = None;
            return;
        }
        let mut open = true;
        let mut close = false;
        let lines = doc.lines();
        egui::Window::new(doc.title())
            .id(egui::Id::new("legal_doc"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([680.0, 480.0])
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(doc.subtitle()).weak());
                ui.add_space(4.0);
                let row_h = ui.text_style_height(&egui::TextStyle::Monospace) + ui.spacing().item_spacing.y;
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    egui::ScrollArea::both()
                        .max_height(420.0)
                        .auto_shrink([false, false])
                        .show_rows(ui, row_h, lines.len(), |ui, range| {
                            for line in &lines[range] {
                                ui.label(egui::RichText::new(*line).monospace());
                            }
                        });
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("📋 Copiar texto").clicked() {
                        ctx.copy_text(doc.text().to_string());
                        self.message = format!("{} copiado para a área de transferência.", doc.title());
                    }
                    if ui.button("   Fechar   ").clicked() {
                        close = true;
                    }
                });
            });
        if !open || close {
            self.doc_view = None;
        }
    }

    /// Faixa inferior com todas as informações do arquivo selecionado
    fn details_panel(&mut self, ctx: &egui::Context) {
        let Some(sel) = self.selected.filter(|&i| i < self.entries.len()) else {
            self.details = None;
            return;
        };
        let path = self.entries[sel].path.clone();

        // Lê detalhes e ícone só quando a seleção muda
        if self.details.as_ref().map(|d| d.path != path).unwrap_or(true) {
            let info = fileinfo::read_details(&path);
            let icon = fileinfo::icon_rgba(&path).map(|(w, h, px)| {
                ctx.load_texture(
                    format!("icon:{}", path.display()),
                    egui::ColorImage::from_rgba_unmultiplied([w, h], &px),
                    egui::TextureOptions::LINEAR,
                )
            });
            self.details = Some(SelectedDetails { path: path.clone(), info, icon });
        }

        let fill = if ctx.style().visuals.dark_mode {
            egui::Color32::from_rgb(34, 38, 46)
        } else {
            egui::Color32::from_rgb(240, 243, 248)
        };
        let mut copy: Option<(String, &'static str)> = None;
        let mut open_folder = false;

        egui::TopBottomPanel::bottom("details")
            .frame(egui::Frame::none().fill(fill).inner_margin(egui::Margin::symmetric(14.0, 10.0)))
            .show(ctx, |ui| {
                let e = &self.entries[sel];
                let d = self.details.as_ref().unwrap();
                let info = &d.info;

                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("Arquivo selecionado (#{})", sel + 1)).strong().color(ACCENT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("📂 Abrir pasta").on_hover_text("Mostrar o arquivo no Explorer").clicked() {
                            open_folder = true;
                        }
                        if ui.small_button("📋 Copiar caminho").clicked() {
                            copy = Some((info.full_path.clone(), "Caminho copiado para a área de transferência."));
                        }
                    });
                });
                ui.add_space(4.0);

                ui.horizontal_top(|ui| {
                    // Ícone do arquivo (como no Explorer)
                    let icon_size = egui::vec2(48.0, 48.0);
                    match &d.icon {
                        Some(tex) => {
                            ui.add(egui::Image::new(tex).fit_to_exact_size(icon_size));
                        }
                        None => {
                            ui.add_sized(icon_size, egui::Label::new(egui::RichText::new("📄").size(36.0)));
                        }
                    }
                    ui.add_space(10.0);

                    let key = |ui: &mut egui::Ui, k: &str| {
                        ui.label(egui::RichText::new(k).weak());
                    };
                    egui::Grid::new("details_grid").num_columns(4).spacing([10.0, 3.0]).show(ui, |ui| {
                        key(ui, "Nome:");
                        ui.label(egui::RichText::new(&info.name).strong());
                        key(ui, "Tipo:");
                        ui.label(format!("{} ({})", info.type_name, info.extension));
                        ui.end_row();

                        key(ui, "Pasta:");
                        ui.add(egui::Label::new(&info.folder).selectable(true));
                        key(ui, "Tamanho:");
                        ui.label(format!("{} ({} bytes)", fmt_size(info.size), fileinfo::thousands(info.size)));
                        ui.end_row();

                        key(ui, "Criado em:");
                        ui.label(&info.created);
                        key(ui, "Modificado em:");
                        ui.label(&info.modified);
                        ui.end_row();

                        key(ui, "Acessado em:");
                        ui.label(&info.accessed);
                        key(ui, "Atributos:");
                        ui.label(&info.attributes);
                        ui.end_row();

                        key(ui, "Situação:");
                        ui.label(status_text(&e.status));
                        key(ui, "Comparação:");
                        ui.label(if e.compare.is_empty() { "—" } else { e.compare.as_str() });
                        ui.end_row();

                        key(ui, "Arquivo .txt:");
                        let txt = txt_path(&e.path, self.algo);
                        let txt_name = txt.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        if txt.is_file() {
                            ui.label(txt_name).on_hover_text(txt.display().to_string());
                        } else {
                            ui.label(egui::RichText::new(format!("{txt_name} (não existe)")).weak());
                        }
                        key(ui, "Algoritmo:");
                        ui.label(self.algo.name());
                        ui.end_row();

                        key(ui, &format!("Hash {}:", self.algo.name()));
                        match &e.hash {
                            Some(h) => {
                                ui.horizontal(|ui| {
                                    ui.add(egui::Label::new(egui::RichText::new(h).monospace()).selectable(true));
                                    if ui.small_button("📋").on_hover_text("Copiar hash").clicked() {
                                        copy = Some((h.clone(), "Hash copiado para a área de transferência."));
                                    }
                                });
                            }
                            None => {
                                ui.label(egui::RichText::new("Ainda não calculado.").weak());
                            }
                        }
                        ui.end_row();
                    });
                });

                if let Some(err) = &info.error {
                    ui.colored_label(egui::Color32::from_rgb(220, 60, 60), err);
                }
                if !e.note.is_empty() {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Observação:").weak());
                        ui.label(&e.note);
                    });
                }
            });

        if let Some((text, msg)) = copy {
            ctx.copy_text(text);
            self.message = msg.into();
        }
        if open_folder {
            let mut cmd = std::process::Command::new("explorer");
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.raw_arg(format!("/select,\"{}\"", path.display()));
            }
            #[cfg(not(windows))]
            cmd.arg(path.parent().unwrap_or(&path));
            let _ = cmd.spawn();
        }
    }
}

const ACCENT: egui::Color32 = egui::Color32::from_rgb(37, 99, 205);

/// Ícone "#" desenhado: quadrado arredondado azul com o símbolo de hash em branco
fn draw_hash_icon(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, size * 0.2, ACCENT);
    let s = egui::Stroke::new(size * 0.08, egui::Color32::WHITE);
    let at = |x: f32, y: f32| rect.min + egui::vec2(x * size, y * size);
    // duas barras verticais inclinadas e duas horizontais
    p.line_segment([at(0.42, 0.22), at(0.34, 0.78)], s);
    p.line_segment([at(0.66, 0.22), at(0.58, 0.78)], s);
    p.line_segment([at(0.24, 0.40), at(0.78, 0.40)], s);
    p.line_segment([at(0.22, 0.60), at(0.76, 0.60)], s);
}

/// Mesmo ícone em pixels (RGBA), com `size` x `size` pixels
#[allow(non_snake_case)]
fn hash_icon_rgba(size: usize) -> Vec<u8> {
    let N = size;
    let mut rgba = vec![0u8; N * N * 4];
    let r = N as f32 * 0.1875; // raio do canto
    let dist_seg = |px: f32, py: f32, (ax, ay): (f32, f32), (bx, by): (f32, f32)| {
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        ((px - ax - t * dx).powi(2) + (py - ay - t * dy).powi(2)).sqrt()
    };
    let n = N as f32;
    let segs = [
        ((0.42, 0.22), (0.34, 0.78)),
        ((0.66, 0.22), (0.58, 0.78)),
        ((0.24, 0.40), (0.78, 0.40)),
        ((0.22, 0.60), (0.76, 0.60)),
    ];
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // dentro do quadrado arredondado?
            let cx = fx.clamp(r, n - r);
            let cy = fy.clamp(r, n - r);
            if (fx - cx).powi(2) + (fy - cy).powi(2) > r * r {
                continue;
            }
            let on_hash = segs.iter().any(|&((ax, ay), (bx, by))| {
                dist_seg(fx, fy, (ax * n, ay * n), (bx * n, by * n)) <= n * 0.045
            });
            let c = if on_hash { [255, 255, 255, 255] } else { [37, 99, 205, 255] };
            rgba[(y * N + x) * 4..(y * N + x) * 4 + 4].copy_from_slice(&c);
        }
    }
    rgba
}

const APP_AUTHOR: &str = "Leonidio Alves de Moraes Junior";
const APP_COPYRIGHT: &str = "Copyright © 2026 Leonidio Alves de Moraes Junior";
const LICENSE_TEXT: &str = include_str!("../LICENSE");
const THIRD_PARTY_TEXT: &str = include_str!("../THIRD-PARTY-NOTICES.txt");

/// Documentos legais que podem ser abertos pela janela "Sobre"
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LegalDoc {
    License,
    ThirdParty,
}

impl LegalDoc {
    fn title(self) -> &'static str {
        match self {
            LegalDoc::License => "Licença de uso",
            LegalDoc::ThirdParty => "Componentes de terceiros",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            LegalDoc::License => "Licença MIT. O texto em inglês é a versão oficial; a tradução é informativa.",
            LegalDoc::ThirdParty => "Bibliotecas de código aberto incluídas neste programa e suas licenças.",
        }
    }

    fn text(self) -> &'static str {
        match self {
            LegalDoc::License => LICENSE_TEXT,
            LegalDoc::ThirdParty => THIRD_PARTY_TEXT,
        }
    }

    /// Linhas do texto, calculadas uma única vez (o arquivo de terceiros é grande)
    fn lines(self) -> &'static [&'static str] {
        static LICENSE: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
        static THIRD: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
        let cell = match self {
            LegalDoc::License => &LICENSE,
            LegalDoc::ThirdParty => &THIRD,
        };
        cell.get_or_init(|| self.text().lines().collect())
    }
}

/// Localiza o "Manual de Uso.pdf": na pasta do executável (instalação) ou em
/// docs/ do projeto (execução a partir de target/release ou target/debug).
fn manual_path() -> Option<PathBuf> {
    const NOME: &str = "Manual de Uso.pdf";
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    [dir.join(NOME), dir.join("..").join("..").join("docs").join(NOME)]
        .into_iter()
        .find(|p| p.is_file())
}

/// Texto copiado pelo botão "Copiar informações"
fn about_text() -> String {
    format!(
        "Calculadora de Hash (rHash)\nVersão {}\n{}\nLicença: MIT\nSistema: {} {}\n",
        env!("CARGO_PKG_VERSION"),
        APP_COPYRIGHT,
        std::env::consts::OS,
        std::env::consts::ARCH,
    )
}

/// Ícone da barra de título / barra de tarefas
fn window_icon() -> egui::IconData {
    egui::IconData { rgba: hash_icon_rgba(64), width: 64, height: 64 }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Calculadora de Hash")
            .with_icon(window_icon())
            .with_inner_size([1150.0, 760.0])
            .with_min_inner_size([820.0, 600.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "Calculadora de Hash",
        options,
        Box::new(|_cc| {
            let mut app = App::default();
            // Arquivos passados como argumento (ex.: arrastados sobre o .exe)
            let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
            if !args.is_empty() {
                app.add_paths(args);
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legal_docs_embedded() {
        assert!(LegalDoc::License.text().contains("MIT License"));
        assert!(LegalDoc::License.text().contains("Leonidio Alves de Moraes Junior"));
        assert!(LegalDoc::ThirdParty.text().contains("eframe"));
        assert!(LegalDoc::ThirdParty.lines().len() > 100);
        assert!(about_text().contains(env!("CARGO_PKG_VERSION")));
    }

    fn tmp_file(name: &str, data: &[u8]) -> PathBuf {
        let dir = std::env::temp_dir().join("calc_hash_tests");
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        fs::write(&p, data).unwrap();
        p
    }

    #[test]
    fn known_hashes() {
        let p = tmp_file("abc.bin", b"abc");
        assert_eq!(hash_file(&p, Algo::Md5, |_| {}).unwrap(), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(hash_file(&p, Algo::Sha1, |_| {}).unwrap(), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(
            hash_file(&p, Algo::Sha256, |_| {}).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn saves_txt_and_detects_change() {
        let p = tmp_file("doc.txt", b"versao 1");
        let _ = fs::remove_file(txt_path(&p, Algo::Sha256));
        let o = process(&p, Algo::Sha256, true, |_| {}).unwrap();
        let txt = o.txt.unwrap();
        assert_eq!(txt.file_name().unwrap(), "doc.txt.sha256.txt");
        assert_eq!(fs::read_to_string(&txt).unwrap(), format!("{} *doc.txt\n", o.hash));
        assert_eq!(o.previous_match, None);
        assert_eq!(process(&p, Algo::Sha256, true, |_| {}).unwrap().previous_match, Some(true));
        fs::write(&p, b"versao 2").unwrap();
        assert_eq!(process(&p, Algo::Sha256, true, |_| {}).unwrap().previous_match, Some(false));
    }

    #[test]
    fn compare_groups() {
        let a = tmp_file("a.bin", b"igual");
        let b = tmp_file("b.bin", b"diferente");
        let c = tmp_file("c.bin", b"igual");
        let mut app = App::default();
        app.add_paths([a, b, c]);
        for e in &mut app.entries {
            e.hash = Some(hash_file(&e.path, Algo::Sha256, |_| {}).unwrap());
        }
        app.compare();
        assert_eq!(app.entries[0].compare, "= Igual a #3");
        assert_eq!(app.entries[1].compare, "≠ Diferente dos demais");
        assert_eq!(app.entries[2].compare, "= Igual a #1");
        assert_eq!(
            app.message,
            "Comparação SHA-256: 1 grupo com 2 arquivos iguais e 1 arquivo diferente dos demais."
        );
    }

    #[test]
    fn pdf_report_with_icons() {
        let a = tmp_file("rel_a.bin", b"igual");
        let b = tmp_file("rel_b.bin", b"diferente");
        let exe = std::env::current_exe().unwrap();
        let mut app = App::default();
        app.algo = Algo::Sha512;
        app.add_paths([a, b, exe]);
        for e in &mut app.entries {
            e.hash = Some(hash_file(&e.path, Algo::Sha512, |_| {}).unwrap());
            e.status = Status::Done;
        }
        app.compare();
        let r = app.build_report();
        assert_eq!(r.summary[3].1, "Os 3 arquivos são diferentes entre si.");
        let pdf = report::build_pdf(&r);
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Im0") && text.contains("/SMask"));
        // a tabela xref aponta para o início de cada objeto
        let xref: usize = text.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        let tail = std::str::from_utf8(&pdf[xref..]).unwrap();
        let entries: Vec<usize> = tail.lines().skip(3).take_while(|l| l.ends_with(" n ")).map(|l| l[..10].parse().unwrap()).collect();
        for (i, off) in entries.iter().enumerate() {
            assert!(pdf[*off..].starts_with(format!("{} 0 obj", i + 1).as_bytes()));
        }
        if let Ok(dir) = std::env::var("CALC_HASH_PDF_OUT") {
            fs::write(Path::new(&dir).join("relatorio_teste.pdf"), &pdf).unwrap();
        }
    }

    #[test]
    fn printer_glyph_available() {
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |_| {});
        assert!(ctx.fonts(|f| f.has_glyphs(&egui::FontId::proportional(14.0), "🖶")));
    }

    #[test]
    fn plural_texts() {
        assert_eq!(qtd(1, "arquivo", "arquivos"), "1 arquivo");
        assert_eq!(qtd(0, "arquivo", "arquivos"), "0 arquivos");
        assert_eq!(qtd(8, "arquivo diferente", "arquivos diferentes"), "8 arquivos diferentes");
        let mut app = App::default();
        app.add_paths([tmp_file("p1.bin", b"x")]);
        assert_eq!(app.message, "1 arquivo adicionado. Total na lista: 1 arquivo.");
    }

    #[test]
    fn concurrent_workers_hash_all_files() {
        let paths: Vec<PathBuf> = (0..10)
            .map(|i| tmp_file(&format!("conc_{i}.bin"), &vec![i as u8; 300_000 + i * 1000]))
            .collect();
        let mut app = App::default();
        app.save_txt = false;
        app.workers = 4;
        app.add_paths(paths.clone());
        app.start_calc(&egui::Context::default(), true);
        assert_eq!(app.active_workers, 4);
        let start = std::time::Instant::now();
        while app.busy() {
            assert!(start.elapsed().as_secs() < 30, "timeout");
            app.poll_worker();
            thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(app.jobs_done, 10);
        for (e, p) in app.entries.iter().zip(&paths) {
            assert!(matches!(e.status, Status::Done));
            assert_eq!(e.hash.as_deref().unwrap(), hash_file(p, Algo::Sha256, |_| {}).unwrap());
            assert!(e.elapsed.is_some_and(|d| d.as_secs() < 30));
        }
        // recalcular apaga o tempo até o arquivo terminar de novo
        app.reset_hashes();
        assert!(app.entries[0].elapsed.is_none());
    }

    #[test]
    fn elapsed_texts() {
        assert_eq!(fmt_elapsed(Duration::from_millis(15)), "15 ms");
        assert_eq!(fmt_elapsed(Duration::from_millis(999)), "999 ms");
        assert_eq!(fmt_elapsed(Duration::from_millis(4210)), "4.21 s");
        assert_eq!(fmt_elapsed(Duration::from_millis(59_994)), "59.99 s");
        assert_eq!(fmt_elapsed(Duration::from_millis(125_000)), "2 min 05 s");
        assert_eq!(fmt_elapsed(Duration::from_millis(3_720_000)), "1 h 02 min");
    }
}
