//! Emit the same Turtle port schema as rsAirwindows/lv2, without editor metadata.
#![forbid(unsafe_code)]

use airwindows_dsp::Metadata;
use airwindows_plus_lv2::{EFFECTS, FIRST, plain};
use std::{
    env,
    fs::File,
    io::{self, BufWriter, Write},
    path::PathBuf,
};

const PREFIXES: &str = r"@prefix doap: <http://usefulinc.com/ns/doap#> .
@prefix lv2: <http://lv2plug.in/ns/lv2core#> .
@prefix pprops: <http://lv2plug.in/ns/ext/port-props#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix units: <http://lv2plug.in/ns/extensions/units#> .";

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

// Only label linear ports in physical units. The LV2 port of a nonlinear
// control carries normalized travel even if its readout has a unit.
fn unit(out: &mut impl Write, label: &str) -> io::Result<()> {
    let name = match label {
        "" => return Ok(()),
        "%" => "pc",
        "dB" => "db",
        "Hz" => "hz",
        "kHz" => "khz",
        "ms" => "ms",
        "s" => "s",
        "min" => "min",
        "BPM" => "bpm",
        "°" => "degree",
        "×" => "coef",
        "semitones" => "semitone12TET",
        _ => {
            let symbol = escape(label);
            return write!(
                out,
                r#" ; units:unit [ a units:Unit ; rdfs:label "{symbol}" ; units:symbol "{symbol}" ]"#
            );
        }
    };
    write!(out, " ; units:unit units:{name}")
}

fn ports(out: &mut impl Write, desc: &Metadata) -> io::Result<()> {
    writeln!(out, "    lv2:port")?;
    for (i, name) in ["Input L", "Input R", "Output L", "Output R"]
        .iter()
        .enumerate()
    {
        let direction = if i < 2 { "InputPort" } else { "OutputPort" };
        let symbol = name.to_ascii_lowercase().replace(' ', "_");
        writeln!(
            out,
            r#"    [ a lv2:AudioPort, lv2:{direction} ; lv2:index {i} ; lv2:symbol "{symbol}" ; lv2:name "{name}" ],"#
        )?;
    }
    for (i, p) in desc.params.iter().enumerate() {
        let lo = plain(desc, i, 0.);
        let hi = plain(desc, i, 1.);
        write!(
            out,
            r#"    [ a lv2:ControlPort, lv2:InputPort ; lv2:index {} ; lv2:symbol "p{}" ; lv2:name "{}" ;
      lv2:minimum {:?} ; lv2:maximum {:?} ; lv2:default {:?}"#,
            FIRST + i,
            i + 1,
            escape(p.name),
            lo.min(hi),
            lo.max(hi),
            plain(desc, i, p.default)
        )?;
        if let Some((_, _, label)) = p.lv2_range() {
            unit(out, label)?;
        }
        if let Some(menu) = desc.menu(i) {
            write!(
                out,
                " ;\n      lv2:portProperty lv2:integer, lv2:enumeration"
            )?;
            for (choice, label) in menu.labels.iter().enumerate() {
                write!(
                    out,
                    " ;\n      lv2:scalePoint [ rdf:value {choice} ; rdfs:label \"{}\" ]",
                    escape(label)
                )?;
            }
        }
        if Some(i) == desc.setup_parameter() {
            write!(out, " ;\n      lv2:portProperty pprops:notAutomatic")?;
        }
        writeln!(out, " ],")?;
    }
    let enabled = FIRST + desc.params.len();
    let latency = enabled + 1;
    writeln!(
        out,
        r#"    [ a lv2:ControlPort, lv2:InputPort ; lv2:index {enabled} ; lv2:symbol "enabled" ; lv2:name "Enabled" ;
      lv2:designation lv2:enabled ; lv2:portProperty lv2:toggled ; lv2:minimum 0.0 ; lv2:maximum 1.0 ; lv2:default 1.0 ],
    [ a lv2:ControlPort, lv2:OutputPort ; lv2:index {latency} ; lv2:symbol "latency" ; lv2:name "Latency" ;
      lv2:designation lv2:latency ; units:unit units:frame ; lv2:portProperty lv2:reportsLatency, lv2:integer ] ."#
    )
}

fn export(manifest: &mut impl Write, plugin: &mut impl Write) -> io::Result<()> {
    let project = env!("CARGO_PKG_REPOSITORY");
    let release = env!("CARGO_PKG_VERSION_MAJOR");
    writeln!(manifest, "{PREFIXES}")?;
    writeln!(
        plugin,
        r#"{PREFIXES}

<{project}> a doap:Project ;
    doap:name "rsAirwindowsPlus" ;
    doap:release [ a doap:Version ; doap:revision "{release}" ] ."#
    )?;
    for registration in EFFECTS {
        let d = registration
            .descriptor()
            .ok_or_else(|| io::Error::other("unregistered LV2 processor"))?;
        let uri = registration.uri.to_str().map_err(io::Error::other)?;
        writeln!(
            manifest,
            "<{uri}> a lv2:Plugin ; lv2:binary <rsAirwindowsPlus.so> ; rdfs:seeAlso <plugin.ttl> ."
        )?;
        writeln!(
            plugin,
            r#"
<{uri}> a lv2:Plugin ;
    doap:name "{}" ;
    lv2:project <{project}> ;
    doap:license <https://opensource.org/license/mit/> ;"#,
            d.plugin_name()
        )?;
        ports(plugin, d)?;
    }
    manifest.flush()?;
    plugin.flush()
}

fn main() -> io::Result<()> {
    let root = PathBuf::from(
        env::args_os()
            .nth(1)
            .ok_or_else(|| io::Error::other("expected an LV2 bundle directory"))?,
    );
    let create = |name: &str| File::create(root.join(name)).map(BufWriter::new);
    export(&mut create("manifest.ttl")?, &mut create("plugin.ttl")?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use airwindows_plus_lv2::normalized;

    #[test]
    fn spectral_ruin_ports_recall_the_full_drive_setting() {
        let registration = &EFFECTS[5];
        assert_eq!(
            registration.uri,
            c"https://github.com/robhanlon22/rsAirwindowsPlus#SpectralRuin"
        );
        let desc = registration.descriptor().expect("spectral clipper");
        // LV2 carries dB and percentages as floats. Tune is logarithmic
        // and therefore carries normalized travel, with 187.5 Hz at 0.5.
        let max_db = (20. * 64_f64.log10()) as f32;
        let ports = [max_db, 0.5, 0., 100., 0., 36.];
        let params = [1., 0.5, 0., 1., 0., 0.36];
        for (i, input) in ports.into_iter().enumerate() {
            assert_eq!(normalized(desc, i, input), Some(params[i]));
            assert_eq!(plain(desc, i, params[i]), input);
        }
        assert_eq!(plain(desc, 0, 0.), 0.);
        assert_eq!(normalized(desc, 0, -1.), Some(0.));
        assert_eq!(normalized(desc, 0, max_db + 1.), Some(1.));
    }

    #[test]
    fn every_plus_effect_has_one_uri_and_preserves_parameter_defaults() -> io::Result<()> {
        let (mut index, mut data) = (Vec::new(), Vec::new());
        export(&mut index, &mut data)?;
        let index = String::from_utf8(index).expect("manifest");
        let data = String::from_utf8(data).expect("ports");
        let mut ports = 0;
        assert_eq!(EFFECTS.len(), airwindows_plus::entries().len());
        for (registered, entry) in EFFECTS.iter().zip(airwindows_plus::entries()) {
            let desc = entry.descriptor();
            assert_eq!(registered.descriptor().expect("registration").key, desc.key);
            let uri = registered.uri.to_str().expect("ASCII URI");
            assert_eq!(index.matches(uri).count(), 1);
            assert_eq!(data.matches(uri).count(), 1);
            ports += FIRST + desc.params.len() + 2;
            for (i, param) in desc.params.iter().enumerate() {
                let default = plain(desc, i, param.default);
                assert_eq!(normalized(desc, i, default), Some(param.default));
                assert_eq!(normalized(desc, i, f32::NAN), None);
                if let Some(menu) = desc.menu(i) {
                    for step in 0..menu.labels.len() {
                        let value = normalized(desc, i, step as f32).expect("menu step");
                        assert_eq!(plain(desc, i, value), step as f32);
                    }
                }
            }
        }
        assert_eq!(data.matches("lv2:index ").count(), ports);
        assert_eq!(data.matches("pprops:notAutomatic").count(), 1);
        Ok(())
    }

    #[test]
    #[ignore = "requires a packaged Plus LV2 bundle"]
    fn staged_turtle_matches_the_current_registry() -> io::Result<()> {
        let root = PathBuf::from(env::var_os("RSAIRWINDOWS_BUNDLES").expect("staging directory"))
            .join("lv2/rsAirwindowsPlus.lv2");
        let (mut index, mut data) = (Vec::new(), Vec::new());
        export(&mut index, &mut data)?;
        assert_eq!(std::fs::read(root.join("manifest.ttl"))?, index);
        assert_eq!(std::fs::read(root.join("plugin.ttl"))?, data);
        Ok(())
    }
}
