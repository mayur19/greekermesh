//! Bar results: printed as one line and saved as JSON.

use crate::profile::Profile;
use gm_common::json::Value;
use gm_common::GmError;

#[derive(Debug, Clone)]
pub struct BarResult {
    pub bar: String,
    pub pass: u64,
    pub total: u64,
    pub eligible: bool,
    pub self_test: bool,
    /// Self-tests only: did the checker behave as intended.
    pub ok: bool,
    /// The first `NotImplemented` task hit, if any.
    pub blocking: Option<String>,
    pub notes: Vec<String>,
}

impl BarResult {
    pub fn new(bar: &str, p: &Profile, total: u64) -> BarResult {
        BarResult { bar: bar.into(), pass: 0, total, eligible: p.eligible, self_test: false, ok: true, blocking: None, notes: vec![] }
    }

    pub fn self_test(name: &str, pass: u64, total: u64, ok: bool) -> BarResult {
        BarResult { bar: name.into(), pass, total, eligible: true, self_test: true, ok, blocking: None, notes: vec![] }
    }

    /// Record why the product could not be exercised.
    pub fn block(&mut self, e: &GmError) {
        if self.blocking.is_none() {
            self.blocking = Some(match e {
                GmError::NotImplemented { task, what } => format!("{task} ({what})"),
                other => other.to_string(),
            });
        }
    }

    pub fn line(&self) -> String {
        let mut s = format!("{:<28} {:>10} / {:<10}", self.bar, self.pass, self.total);
        if self.self_test {
            s.push_str(if self.ok { " (self-test, not a bar)" } else { " (self-test FAILED)" });
        } else if !self.eligible {
            s.push_str(" NOT ELIGIBLE (below full scale)");
        }
        if let Some(b) = &self.blocking {
            s.push_str(&format!("  blocked by {b}"));
        }
        s
    }

    pub fn to_value(&self) -> Value {
        Value::obj(vec![
            ("bar", Value::str(self.bar.clone())),
            ("pass", Value::Int(self.pass as i64)),
            ("total", Value::Int(self.total as i64)),
            ("eligible", Value::Bool(self.eligible)),
            ("self_test", Value::Bool(self.self_test)),
            ("ok", Value::Bool(self.ok)),
            ("blocking", self.blocking.clone().map(Value::Str).unwrap_or(Value::Null)),
            ("notes", Value::Arr(self.notes.iter().cloned().map(Value::Str).collect())),
        ])
    }

    pub fn from_value(v: &Value) -> Option<BarResult> {
        Some(BarResult {
            bar: v.str_field("bar")?.to_string(),
            pass: v.u64_field("pass")?,
            total: v.u64_field("total")?,
            eligible: v.get("eligible")?.as_bool()?,
            self_test: v.get("self_test")?.as_bool()?,
            ok: v.get("ok").and_then(|b| b.as_bool()).unwrap_or(true),
            blocking: v.str_field("blocking").map(String::from),
            notes: v.get("notes").and_then(|a| a.as_arr()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
        })
    }

    pub fn save(&self, p: &Profile) {
        let dir = p.root.join("results");
        if std::fs::create_dir_all(&dir).is_ok() {
            let _ = std::fs::write(dir.join(format!("{}.json", self.bar)), self.to_value().to_json());
        }
    }
}
