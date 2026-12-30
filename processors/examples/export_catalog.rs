//! Export the Plus manual in the same JSON format as the suite's export_catalog.
#![forbid(unsafe_code)]

use airwindows_dsp::Metadata;
use airwindows_manual::{Collection, Entry};
use airwindows_plus::MANUAL;
use serde_json::{Value, json};

const RATES: [u32; 6] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000];

fn main() -> serde_json::Result<()> {
    let effects: Vec<_> = MANUAL.iter().map(effect).collect();
    serde_json::to_writer(std::io::stdout().lock(), &effects)
}

fn effect(entry: &Entry) -> Value {
    let desc = entry.metadata;
    let params: Vec<_> = (0..desc.params.len()).map(|i| parameter(desc, i)).collect();
    let latency =
        RATES.map(|rate| json!({"rate": rate, "samples": desc.latency_at(f64::from(rate))}));
    let mut setup_latency = Vec::new();
    if let Some(i) = desc.setup_parameter() {
        for value in menu_values(desc, i) {
            setup_latency.push(json!({
                "option": desc.display(i, value),
                "samples": desc.configured_latency(44_100., |_| value as f32),
            }));
        }
    }
    json!({
        "name": desc.name,
        "plugin": desc.plugin_name(),
        "id": desc.id(),
        "auSubtype": u32::from_be_bytes(desc.au_subtype()),
        "auv3Subtype": u32::from_be_bytes(desc.auv3_subtype()),
        "parent": desc.parent,
        "module": entry.module,
        "category": entry.category,
        "recommended": entry.belongs(Collection::Recommended),
        "basic": entry.belongs(Collection::Basic),
        "latest": entry.belongs(Collection::Latest),
        "console": entry.console,
        "compatible": entry.mono,
        "summary": entry.summary,
        "guide": entry.guide,
        "signalPath": entry.signal_path,
        "article": entry.article,
        "mono": desc.mono,
        "params": params,
        "latency": latency,
        "setupLatency": setup_latency,
    })
}

// Read the actual host positions, including uneven menu intervals.
fn menu_values(desc: &Metadata, i: usize) -> impl Iterator<Item = f64> + '_ {
    (0..=desc.menu_steps(i)).filter_map(move |step| desc.menu_value(i, step))
}

fn parameter(desc: &Metadata, i: usize) -> Value {
    let param = &desc.params[i];
    let options: Vec<_> = menu_values(desc, i).map(|x| desc.display(i, x)).collect();
    json!({
        "name": param.name,
        "default": param.default,
        "display": desc.display(i, f64::from(param.default)),
        "unit": desc.unit(i),
        "separator": desc.unit_separator(i),
        "min": desc.display(i, 0.),
        "max": desc.display(i, 1.),
        "options": options,
        "setup": desc.setup_parameter() == Some(i),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_order_and_setup_delays_match_the_native_processor() {
        let entry = MANUAL
            .iter()
            .find(|e| e.metadata.name == "Madoggy")
            .expect("Madoggy");
        let item = effect(entry);
        assert_eq!(item["parent"], "Mackity");
        assert_eq!(item["params"][2]["setup"], true);
        assert_eq!(
            item["params"][2]["options"],
            json!(["1×", "2×", "4×", "8×"])
        );
        assert_eq!(
            item["setupLatency"],
            json!([
                {"option": "1×", "samples": 0},
                {"option": "2×", "samples": 64},
                {"option": "4×", "samples": 80},
                {"option": "8×", "samples": 84},
            ])
        );
    }
}
