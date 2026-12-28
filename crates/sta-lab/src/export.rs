//! Material für den Bericht: Tabellen als CSV und eine Zusammenfassung. Kein Berichtstext, den schreibt die Gruppe.
//!
//! Enthalten ist, was die Gruppe in der App sieht: übernommene Werte, gültige Auswertungen, aufgedeckte Urteile.

use serde_json::Value;
use sta_core::{stage_title, Device, Result, State, Template};
use uuid::Uuid;

use crate::evaluate::{evaluate, Evaluation, Series};
use crate::judge::question;
use crate::setup::{de, describe_fixed, design, factors, slots, target, text, thousandths, FactorSpec, Setting};
use crate::view::{self, StepView, Viewer};

/// Eine Datei im Archiv: Pfad und Inhalt.
pub type File = (String, String);

/// Tabelle für Excel in deutscher Einstellung: Semikolon, Komma in Zahlen, UTF-8 mit Kennung.
struct Table(String);

impl Table {
    fn new(head: &[&str]) -> Table {
        let mut table = Table("\u{feff}".into());
        table.row(head.iter().map(|h| words(h)));
        table
    }

    fn row(&mut self, cells: impl IntoIterator<Item = String>) {
        self.0.push_str(&cells.into_iter().collect::<Vec<_>>().join(";"));
        self.0.push_str("\r\n");
    }
}

/// Text in einer Zelle. Beginnt er wie eine Formel, macht ein Hochkomma ihn wieder zu Text.
fn words(text: &str) -> String {
    let safe = match text.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        true => format!("'{text}"),
        false => text.to_string(),
    };
    format!("\"{}\"", safe.replace('"', "\"\""))
}

fn number(v: f64, digits: usize) -> String {
    format!("{v:.digits$}").replace('.', ",")
}

fn maybe(v: Option<f64>, digits: usize) -> String {
    v.map(|v| number(v, digits)).unwrap_or_default()
}

fn yes(v: bool) -> String {
    words(if v { "ja" } else { "nein" })
}

fn label(f: &FactorSpec) -> String {
    if f.unit.is_empty() {
        f.name.clone()
    } else {
        format!("{} in {}", f.name, f.unit)
    }
}

fn setting(settings: &[Setting]) -> String {
    settings
        .iter()
        .map(|s| format!("{} {} {}", s.name, de(s.value), s.unit).trim().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Messwerte eines Schritts.
fn measurements(view: &StepView) -> String {
    let grid = view.rows.iter().any(|r| r.person.is_some());
    let mut head = vec![if grid { "Nummer" } else { "Wurf" }.to_string()];
    head.extend(grid.then(|| "Person".to_string()));
    head.extend(view.rows[0].setting.iter().map(|s| {
        if s.unit.is_empty() {
            s.name.clone()
        } else {
            format!("{} in {}", s.name, s.unit)
        }
    }));
    head.extend(["Weite in cm", "Gültig", "Eingetragen von"].map(String::from));
    let mut table = Table::new(&head.iter().map(String::as_str).collect::<Vec<_>>());
    for r in &view.rows {
        let mut cells = vec![r.number.to_string()];
        cells.extend(r.person.as_ref().map(|p| words(p)));
        cells.extend(r.setting.iter().map(|s| de(s.value)));
        cells.extend([maybe(r.cm, 1), yes(r.cm.is_some()), words(&r.from)]);
        table.row(cells);
    }
    table.0
}

fn plan(state: &State) -> Result<String> {
    let (factors, design) = (factors(state)?, design(state)?);
    let mut head = vec!["Wurf".to_string(), "Block".into(), "Mitte".into()];
    head.extend(factors.iter().map(|f| format!("{} kodiert", f.name)));
    head.extend(factors.iter().map(label));
    head.push("Weite in cm".into());
    let mut table = Table::new(&head.iter().map(String::as_str).collect::<Vec<_>>());
    for run in &design.runs {
        let mm = state.rows.get("trials").and_then(|r| r.get(&(run.number as u32, 0))).and_then(|m| m.mm);
        let mut cells = vec![run.number.to_string(), run.block.to_string(), yes(run.center)];
        cells.extend(run.coded.iter().map(|c| de(*c)));
        cells.extend(factors.iter().zip(&run.coded).map(|(f, c)| de(f.value(*c))));
        cells.push(maybe(mm.map(|mm| mm as f64 / 10.0), 1));
        table.row(cells);
    }
    Ok(table.0)
}

/// Tabellen und Zeilen für die Zusammenfassung zu einer Auswertung.
fn result(e: &Evaluation) -> (Vec<(&'static str, String)>, Vec<String>) {
    let series = |s: &Series| {
        let mut lines = vec![
            format!(
                "Mittelwert {} cm, Standardabweichung {} cm, {} Würfe",
                number(s.summary.mean, 1),
                number(s.summary.sd, 1),
                s.values.len()
            ),
            format!(
                "Kleinster Wert {} cm, größter {} cm, Spannweite {} cm",
                number(s.summary.min, 1),
                number(s.summary.max, 1),
                number(s.summary.range, 1)
            ),
            format!("Im Zielbereich: {} von {}", s.inside, s.values.len()),
        ];
        if !s.misses.is_empty() {
            lines.push(format!("Fehlwürfe ohne Einfluss auf die Rechnung: {}", s.misses.len()));
        }
        lines.extend(s.normal.map(|p| format!("Shapiro-Wilk-Test auf Normalverteilung: p = {}", number(p, 3))));
        lines
    };
    match e {
        Evaluation::Series { series: s, .. } => {
            let mut lines = series(s);
            lines.extend(s.summary.cv.map(|cv| format!("Variationskoeffizient {} %", number(cv, 1))));
            (vec![], lines)
        }
        Evaluation::Type1 { reference, persons } => {
            let mut table = Table::new(&[
                "Person",
                "Mittelwert in cm",
                "Abweichung vom Bezugswert in cm",
                "Wiederholstreuung in cm",
            ]);
            for p in persons {
                table.row([words(&p.name), number(p.mean, 2), number(p.bias, 2), number(p.repeatability, 2)]);
            }
            let line = |p: &crate::evaluate::PersonLine| {
                format!(
                    "{}: Abweichung {} cm, Wiederholstreuung {} cm",
                    p.name,
                    number(p.bias, 2),
                    number(p.repeatability, 2)
                )
            };
            let mut lines = vec![format!("Bezugswert {} cm", number(*reference, 1))];
            lines.extend(persons.iter().map(line));
            (vec![("auswertung", table.0)], lines)
        }
        Evaluation::Gage { grr, .. } => {
            let mut table = Table::new(&["Quelle", "Varianz in cm²", "Anteil an der Varianz in %"]);
            for (name, v) in [
                ("Unterschiede zwischen den Würfen", grr.var_part),
                ("Wiederholbarkeit", grr.var_repeatability),
                ("Reproduzierbarkeit", grr.var_reproducibility),
                ("Messsystem gesamt (GRR)", grr.var_grr),
                ("Gesamt", grr.var_total),
            ] {
                table.row([words(name), number(v, 3), number(100.0 * v / grr.var_total, 2)]);
            }
            let mut lines =
                vec![format!("%GRR = {} % (Verhältnis der Standardabweichungen)", number(grr.percent_grr, 1))];
            lines.extend(grr.distinct_categories.map(|n| format!("Unterscheidbare Klassen: {n}")));
            (vec![("auswertung", table.0)], lines)
        }
        Evaluation::Model {
            effects,
            coefficients,
            sigma,
            r2,
            r2_predicted,
            p_lack_of_fit,
            p_curvature,
            residuals,
            notes,
            equation,
            ..
        } => {
            let mut table =
                Table::new(&["Effekt", "Effekt in cm", "Koeffizient in cm", "p-Wert", "Hebt sich ab", "Im Modell"]);
            for l in effects {
                table.row([
                    words(&l.name),
                    number(l.cm, 2),
                    number(l.cm / 2.0, 2),
                    maybe(l.p, 4),
                    yes(l.clear),
                    yes(l.kept),
                ]);
            }
            let mut terms = Table::new(&["Term", "Koeffizient in cm", "Standardfehler", "p-Wert"]);
            for c in coefficients {
                terms.row([words(&c.name), number(c.value, 3), maybe(c.se, 3), maybe(c.p, 4)]);
            }
            let mut rest = Table::new(&["Wurf", "Laut Modell in cm", "Abweichung in cm"]);
            for r in residuals {
                rest.row([r.number.to_string(), number(r.fitted, 1), number(r.residual, 1)]);
            }
            let mut lines = vec![equation.clone(), format!("R² = {}", number(*r2, 4))];
            lines.extend(r2_predicted.map(|v| format!("R² für neue Würfe (PRESS) = {}", number(v, 4))));
            lines.extend(sigma.map(|s| format!("Reststreuung {} cm", number(s, 1))));
            lines.extend(p_curvature.map(|p| format!("Krümmung: p = {}", number(p, 4))));
            lines.extend(p_lack_of_fit.map(|p| format!("Anpassungstest (Lack of Fit): p = {}", number(p, 4))));
            for l in effects.iter().filter(|l| l.kept) {
                lines.push(format!("Effekt {}: {} cm", l.name, number(l.cm, 1)));
            }
            lines.extend(notes.iter().cloned());
            (vec![("effekte", table.0), ("koeffizienten", terms.0), ("abweichungen", rest.0)], lines)
        }
        Evaluation::Forecast { setting: s, prediction: p, .. } => (
            vec![],
            vec![
                setting(s),
                format!("Erwartete Weite {} cm", number(p.value, 1)),
                format!("95-%-Bereich für einzelne Würfe {} bis {} cm", number(p.pi_low, 1), number(p.pi_high, 1)),
                format!(
                    "95-%-Bereich für den wahren Mittelwert {} bis {} cm",
                    number(p.ci_low, 1),
                    number(p.ci_high, 1)
                ),
            ],
        ),
        Evaluation::Confirmation { series: s, prediction, mean_range, .. } => {
            let mut lines = series(s);
            lines.push(format!(
                "Prognose {} cm; erwarteter Bereich für diesen Mittelwert {} bis {} cm",
                number(prediction.value, 1),
                number(mean_range.0, 1),
                number(mean_range.1, 1)
            ));
            (vec![], lines)
        }
        Evaluation::Chart { numbers, values, chart } => {
            let mut table = Table::new(&["Wurf", "Weite in cm", "Sprung zum Wurf davor in cm", "Auffällig"]);
            for (i, (n, v)) in numbers.iter().zip(values).enumerate() {
                let jump = (i > 0).then(|| chart.moving_ranges[i - 1]);
                let odd = chart.outside.contains(&i)
                    || chart.runs.contains(&i)
                    || (i > 0 && chart.ranges_outside.contains(&(i - 1)));
                table.row([n.to_string(), number(*v, 1), maybe(jump, 1), yes(odd)]);
            }
            let lines = vec![
                format!(
                    "Mitte {} cm, Eingriffsgrenzen {} und {} cm",
                    number(chart.center, 1),
                    number(chart.lower, 1),
                    number(chart.upper, 1)
                ),
                format!(
                    "Mittlerer Sprung {} cm, obere Grenze {} cm",
                    number(chart.mean_range, 1),
                    number(chart.range_upper, 1)
                ),
            ];
            (vec![("auswertung", table.0)], lines)
        }
        Evaluation::Capability { capability: c, .. } => (
            vec![],
            vec![
                format!("Cp = {}, Cpk = {}", number(c.cp, 2), number(c.cpk, 2)),
                format!(
                    "Grenzen {} bis {} cm, im Zielbereich {} von {}",
                    number(c.lower, 1),
                    number(c.upper, 1),
                    c.inside,
                    c.n
                ),
            ],
        ),
        Evaluation::Comparison { before, after, .. } => {
            let mut table = Table::new(&["", "Vorher", "Nachher"]);
            for (b, a) in before.setting.iter().zip(&after.setting) {
                table.row([words(&b.name), de(b.value), de(a.value)]);
            }
            let sides = [before, after];
            let mut line = |name: &str, of: &dyn Fn(&crate::evaluate::Side) -> String| {
                table.row([words(name), of(sides[0]), of(sides[1])]);
            };
            line("Mittelwert in cm", &|s| number(s.series.summary.mean, 1));
            line("Standardabweichung in cm", &|s| number(s.series.summary.sd, 1));
            line("Würfe im Zielbereich", &|s| s.series.inside.to_string());
            line("Gültige Würfe", &|s| s.series.values.len().to_string());
            line("Cp", &|s| maybe(s.capability.as_ref().map(|c| c.cp), 2));
            line("Cpk", &|s| maybe(s.capability.as_ref().map(|c| c.cpk), 2));
            let say = |name: &str, s: &crate::evaluate::Side| {
                format!(
                    "{name}: {} ({} cm im Mittel, Standardabweichung {} cm)",
                    setting(&s.setting),
                    number(s.series.summary.mean, 1),
                    number(s.series.summary.sd, 1)
                )
            };
            (vec![("auswertung", table.0)], vec![say("Vorher", before), say("Nachher", after)])
        }
    }
}

/// Angaben der Projektleitung in Worten.
fn answers(state: &State, step: &str) -> Vec<String> {
    let Some(form) = state.forms.get(step) else { return Vec::new() };
    let factors = factors(state).unwrap_or_default();
    let at = |form: &Value| {
        let one = |f: &FactorSpec| {
            thousandths(form, &f.key).map(|v| format!("{} {} {}", f.name, de(v), f.unit).trim().to_string())
        };
        factors.iter().filter_map(one).collect::<Vec<_>>().join(", ")
    };
    let cm = |key: &str| {
        let values = form.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_i64);
        values.map(|v| number(v as f64 / 1000.0, 1)).collect::<Vec<_>>().join(" / ")
    };
    let texts = |fields: &[(&str, &str)]| -> Vec<String> {
        fields
            .iter()
            .filter(|(k, _)| !text(form, k).is_empty())
            .map(|(k, name)| format!("{name}: {}", text(form, k)))
            .collect()
    };
    let throws = |name: &str| form.get("throws").and_then(Value::as_u64).map(|n| format!("{name}: {n} Würfe"));
    match step {
        "measuring_rule" => texts(&[("tool", "Messmittel"), ("note", "Absprachen")]),
        "factors" => {
            let varied = factors.iter().map(|f| {
                format!("{}: tief {}, hoch {}, Teilung {} {}", f.name, de(f.low), de(f.high), de(f.step), f.unit)
            });
            let fixed = describe_fixed(state);
            let fixed = fixed.iter().map(|s| format!("{}: bleibt auf {} {}", s.name, de(s.value), s.unit));
            varied.chain(fixed).map(|l| l.trim().to_string()).collect()
        }
        "geometry" => ["short", "long"]
            .iter()
            .zip(["Kürzeste Weite", "Längste Weite"])
            .map(|(k, name)| {
                format!("{name}: {} cm bei {}", cm(&format!("{k}_cm")), at(form.get(*k).unwrap_or(&Value::Null)))
            })
            .collect(),
        "target" => target(state).map(|t| vec![format!("{} ± {} cm", de(t.cm), de(t.tolerance))]).unwrap_or_default(),
        "start_setting" => std::iter::once(at(form)).chain(throws("Ausgangslage")).collect(),
        "charter" => texts(&[("problem", "Problem"), ("goal", "Ziel"), ("scope", "Umfang")]),
        "design" => match design(state) {
            Ok(d) => {
                let center = d.runs.iter().filter(|r| r.center).count();
                let each = (d.runs.len() - center) / d.corners;
                vec![format!(
                    "{} Würfe: {} Kombinationen je {each}-mal, dazu {center} in der Mitte",
                    d.runs.len(),
                    d.corners
                )]
            }
            Err(_) => Vec::new(),
        },
        "hand_effects" => [("a", 0), ("b", 1)]
            .iter()
            .filter_map(|(k, i)| Some(format!("{}: {} cm", factors.get(*i)?.name, number(thousandths(form, k)?, 1))))
            .chain(thousandths(form, "ab").map(|v| format!("Wechselwirkung: {} cm", number(v, 1))))
            .collect(),
        "setting" => std::iter::once(at(form)).chain(throws("Bestätigung")).collect(),
        "reflection" => texts(&[
            ("worked", "Was gut funktioniert hat"),
            ("errors", "Fehlerquellen"),
            ("change", "Beim nächsten Mal anders"),
            ("learned", "Lehrreichste Methode"),
        ]),
        _ => Vec::new(),
    }
}

/// Alle Dateien außer den Grafiken; die zeichnet die Oberfläche.
pub fn export(device: &Device, id: &Uuid) -> Result<Vec<File>> {
    let state = device.state(id)?;
    let project = view::project(device, id)?;
    if project.viewer == Viewer::Gone {
        return Err(crate::conflict("Du gehörst nicht mehr zu dieser Gruppe."));
    }
    let mut files: Vec<File> = Vec::new();
    let mut summary =
        vec![project.title.clone(), "=".repeat(project.title.chars().count()), project.assignment.clone()];
    if project.simulated {
        summary.push("SIMULIERTE DATEN aus dem Übungskatapult, keine echten Messwerte.".into());
    }
    let role = |p: &view::PersonView| match p.role {
        sta_core::Role::Lead => "Projektleitung",
        sta_core::Role::Documentation => "Dokumentation",
        sta_core::Role::Member => "Mitglied",
    };
    summary.extend(project.people.iter().map(|p| format!("{}: {}", role(p), p.name)));

    if state.assignment.template == Template::Short || state.forms.contains_key("factors") {
        let mut table = Table::new(&["Faktor", "Einheit", "Tief", "Hoch", "Teilung"]);
        for f in factors(&state)? {
            table.row([words(&f.name), words(&f.unit), de(f.low), de(f.high), de(f.step)]);
        }
        files.push(("daten/00_faktoren.csv".into(), table.0));
    }
    let mut opinions = Table::new(&["Schritt", "Frage", "Person", "Urteil", "Begründung", "Einordnung der App"]);
    let mut any = false;
    let mut stage = None;
    for (i, step) in state.assignment.template.steps().iter().enumerate() {
        if stage != Some(step.stage) {
            stage = Some(step.stage);
            let title = stage_title(step.stage).to_uppercase();
            summary.extend([String::new(), title.clone(), "-".repeat(title.len())]);
        }
        let v = view::step(device, id, step.id, false)?;
        let name = format!("daten/{:02}_{}", i + 1, step.id);
        let mut lines = answers(&state, step.id);
        if !v.rows.is_empty() {
            let content = if step.id == "trials" { plan(&state)? } else { measurements(&v) };
            files.push((format!("{name}.csv"), content));
            lines.push(format!("{} von {} Werten erfasst", v.rows.len(), slots(&state, step.id).len()));
        }
        if state.analysis_is_current(step.id) {
            let (tables, more) = result(&evaluate(&state, step.id)?);
            files.extend(tables.into_iter().map(|(what, table)| (format!("{name}_{what}.csv"), table)));
            lines.extend(more);
        }
        if let Some(j) = v.judgement.filter(|j| j.revealed) {
            let verdict = j.verdict.as_ref();
            for o in &j.opinions {
                any = true;
                let said = match (&o.skipped, o.label) {
                    (Some(why), _) => format!("übersprungen: {why}"),
                    (None, label) => label.unwrap_or("wird noch übermittelt").to_string(),
                };
                let asked = question(step.id).map_or("", |q| q.text);
                opinions
                    .row([step.title, asked, &o.name, &said, &o.reason, verdict.map_or("", |v| v.label)].map(words));
            }
            lines.extend(verdict.map(|v| format!("Einordnung der App: {}. {}", v.label, v.text)));
        }
        if !lines.is_empty() {
            summary.push(String::new());
            summary.push(step.title.to_string());
            summary
                .extend(lines.into_iter().filter(|l| !l.is_empty()).map(|l| format!("  {}", l.replace('\n', "\n  "))));
        }
    }
    if any {
        files.push(("daten/urteile.csv".into(), opinions.0));
    }
    let mut log = Table::new(&["Zeitpunkt (UTC)", "Ereignis"]);
    let mut events: Vec<(String, String)> = project.remarks.iter().map(|r| (r.at.clone(), r.text.clone())).collect();
    events.extend(project.hints.iter().map(|h| (h.at.clone(), format!("Hinweis der Kursleitung: {}", h.text))));
    events.sort();
    if !events.is_empty() {
        for (at, text) in &events {
            log.row([words(at), words(text)]);
        }
        files.push(("daten/verlauf.csv".into(), log.0));
    }
    summary.push(String::new());
    // Der Editor von Windows braucht die Kennung, um Umlaute zu erkennen.
    files.insert(
        0,
        (
            "zusammenfassung.txt".into(),
            format!("\u{feff}{}", summary.join("\r\n").replace("\r\n", "\n").replace('\n', "\r\n")),
        ),
    );
    Ok(files)
}
