//! Verification records. When `ORTHOGON_VERIFY_DIR` is set, every Table-5 test writes its
//! measured values (one JSON file per row) there; `orthogon-tools verify-report` merges them into
//! the design document's verification chapter. Without the variable nothing is written.

use serde::Serialize;

/// One measured case of a verification row.
#[derive(Clone, Debug, Serialize)]
pub struct Case {
    /// Configuration (engine, parameters, signal).
    pub config: String,
    /// Measured value (in the unit of the criterion).
    pub measured: f64,
    /// Pass limit (same unit); the comparison is `measured ≤ limit`.
    pub limit: f64,
    /// Whether the case passed.
    pub pass: bool,
}

/// A verification row (one row of the test matrix, possibly per engine).
#[derive(Clone, Debug, Serialize)]
pub struct Row {
    /// Row number in the test matrix.
    pub row: u32,
    /// Stable identifier (file name).
    pub id: String,
    /// Engine ("FIR", "IIR").
    pub engine: String,
    /// Property under test (document reference).
    pub property: String,
    /// What the test does.
    pub test: String,
    /// Pass criterion as stated in the design document.
    pub criterion: String,
    /// Unit of `measured`/`limit`.
    pub unit: String,
    /// All cases.
    pub cases: Vec<Case>,
}

impl Row {
    pub fn new(
        row: u32,
        id: &str,
        engine: &str,
        property: &str,
        test: &str,
        criterion: &str,
        unit: &str,
    ) -> Self {
        Self {
            row,
            id: id.to_string(),
            engine: engine.to_string(),
            property: property.to_string(),
            test: test.to_string(),
            criterion: criterion.to_string(),
            unit: unit.to_string(),
            cases: Vec::new(),
        }
    }

    /// Records a case; returns whether it passed.
    pub fn case(&mut self, config: impl Into<String>, measured: f64, limit: f64) -> bool {
        let pass = measured <= limit && measured.is_finite();
        self.cases.push(Case {
            config: config.into(),
            measured,
            limit,
            pass,
        });
        pass
    }

    /// Worst case (largest `measured / limit`).
    pub fn worst(&self) -> Option<&Case> {
        self.cases
            .iter()
            .max_by(|a, b| (a.measured / a.limit).total_cmp(&(b.measured / b.limit)))
    }

    /// Writes the record (if requested) and asserts that every case passed.
    pub fn finish(self) {
        if let Ok(dir) = std::env::var("ORTHOGON_VERIFY_DIR") {
            std::fs::create_dir_all(&dir).expect("create verification directory");
            let path = std::path::Path::new(&dir).join(format!("{}.json", self.id));
            let json = serde_json::to_string_pretty(&self).expect("serialise");
            std::fs::write(path, json + "\n").expect("write verification record");
        }
        let failed: Vec<&Case> = self.cases.iter().filter(|c| !c.pass).collect();
        if let Some(w) = self.worst() {
            eprintln!(
                "[row {} {}] {} cases, worst {:.4e} {} (limit {:.4e}) at {}",
                self.row,
                self.engine,
                self.cases.len(),
                w.measured,
                self.unit,
                w.limit,
                w.config
            );
        }
        assert!(
            failed.is_empty(),
            "row {} ({}): {} of {} cases failed; first: {} measured {:.6e} > limit {:.6e}",
            self.row,
            self.id,
            failed.len(),
            self.cases.len(),
            failed[0].config,
            failed[0].measured,
            failed[0].limit
        );
    }
}
