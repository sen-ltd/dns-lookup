//! Pure formatting. Takes a `LookupOutcome` plus a `Palette` and produces
//! the bytes we print to stdout. No I/O, no time, no global state — every
//! function here is unit-testable with constructed inputs.

use std::time::Duration;

use crate::cli::{OutFormat, RecordKind};
use crate::color::Palette;
use crate::resolver::{LookupOutcome, Record};

pub fn format(
    fmt: OutFormat,
    name: &str,
    outcome: &LookupOutcome,
    palette: &Palette,
) -> String {
    match fmt {
        OutFormat::Text => format_text(name, outcome, palette),
        OutFormat::Json => format_json(name, outcome),
        OutFormat::Dig => format_dig(name, outcome),
    }
}

fn format_text(name: &str, outcome: &LookupOutcome, palette: &Palette) -> String {
    let mut out = String::new();

    if outcome.records.is_empty() {
        out.push_str(&format!("{} no records\n", palette.dim(name)));
    } else {
        // group by record type, preserving insertion order
        let mut current: Option<RecordKind> = None;
        for (kind, rec) in &outcome.records {
            if Some(*kind) != current {
                if current.is_some() {
                    out.push('\n');
                }
                out.push_str(&format!(
                    "{}  {}\n",
                    palette.bold(kind.as_str()),
                    palette.dim(name)
                ));
                current = Some(*kind);
            }
            out.push_str(&format!("  {}\n", palette.cyan(&rec.rdata_str())));
        }
    }

    out.push_str(&summary_line(outcome));
    out.push('\n');
    out
}

fn format_dig(name: &str, outcome: &LookupOutcome) -> String {
    let mut out = String::new();
    out.push_str(";; ANSWER SECTION:\n");
    if outcome.records.is_empty() {
        out.push_str(";; (no records)\n");
    } else {
        for (_, rec) in &outcome.records {
            out.push_str(&format!(
                "{}.\t300\tIN\t{}\t{}\n",
                name,
                rec.type_str(),
                rec.rdata_str()
            ));
        }
    }
    out.push('\n');
    out.push_str(&format!(";; {}\n", summary_line(outcome)));
    out
}

fn format_json(name: &str, outcome: &LookupOutcome) -> String {
    // Hand-rolled to avoid pulling in serde for one type. Fields are
    // string-only or scalar-only, so escaping is a small set.
    let mut out = String::new();
    out.push('{');
    out.push_str(&format!(r#""name":{},"#, json_str(name)));
    out.push_str(&format!(r#""server":{},"#, json_str(&outcome.server)));
    out.push_str(&format!(
        r#""duration_ms":{},"#,
        outcome.duration.as_millis()
    ));
    out.push_str(&format!(r#""count":{},"#, outcome.records.len()));
    out.push_str(r#""answers":["#);
    for (i, (kind, rec)) in outcome.records.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('{');
        out.push_str(&format!(r#""type":{},"#, json_str(kind.as_str())));
        match rec {
            Record::A(ip) | Record::Aaaa(ip) => {
                out.push_str(&format!(r#""value":{}"#, json_str(&ip.to_string())));
            }
            Record::Mx { preference, exchange } => {
                out.push_str(&format!(
                    r#""preference":{},"exchange":{}"#,
                    preference,
                    json_str(exchange)
                ));
            }
            Record::Txt(s) => {
                out.push_str(&format!(r#""value":{}"#, json_str(s)));
            }
            Record::Cname(s) | Record::Ns(s) => {
                out.push_str(&format!(r#""value":{}"#, json_str(s)));
            }
            Record::Soa {
                mname,
                rname,
                serial,
                refresh,
                retry,
                expire,
                minimum,
            } => {
                out.push_str(&format!(
                    r#""mname":{},"rname":{},"serial":{},"refresh":{},"retry":{},"expire":{},"minimum":{}"#,
                    json_str(mname),
                    json_str(rname),
                    serial,
                    refresh,
                    retry,
                    expire,
                    minimum
                ));
            }
        }
        out.push('}');
    }
    out.push_str("]}\n");
    out
}

fn summary_line(outcome: &LookupOutcome) -> String {
    format!(
        "answered by {} in {}, {} {}",
        outcome.server,
        format_duration(outcome.duration),
        outcome.records.len(),
        if outcome.records.len() == 1 { "record" } else { "records" }
    )
}

fn format_duration(d: Duration) -> String {
    let ms = d.as_millis();
    if ms < 1000 {
        format!("{ms} ms")
    } else {
        format!("{:.2} s", d.as_secs_f64())
    }
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

    fn outcome(records: Vec<(RecordKind, Record)>) -> LookupOutcome {
        LookupOutcome {
            records,
            server: "1.1.1.1:53/udp".into(),
            duration: Duration::from_millis(42),
        }
    }

    fn a(ip: &str) -> Record {
        Record::A(IpAddr::V4(ip.parse::<Ipv4Addr>().unwrap()))
    }
    fn aaaa(ip: &str) -> Record {
        Record::Aaaa(IpAddr::V6(ip.parse::<Ipv6Addr>().unwrap()))
    }

    #[test]
    fn text_groups_by_type() {
        let oc = outcome(vec![
            (RecordKind::A, a("93.184.216.34")),
            (RecordKind::A, a("93.184.216.35")),
            (
                RecordKind::Mx,
                Record::Mx { preference: 10, exchange: "mx.example.com".into() },
            ),
        ]);
        let out = format_text("example.com", &oc, &Palette::off());
        assert!(out.contains("A  example.com"));
        assert!(out.contains("93.184.216.34"));
        assert!(out.contains("93.184.216.35"));
        assert!(out.contains("MX  example.com"));
        assert!(out.contains("10 mx.example.com"));
        assert!(out.contains("3 records"));
    }

    #[test]
    fn text_handles_empty_with_dim_no_records() {
        let oc = outcome(vec![]);
        let out = format_text("nope.example", &oc, &Palette::off());
        assert!(out.contains("no records"));
        assert!(out.contains("0 records"));
    }

    #[test]
    fn text_singular_record_word() {
        let oc = outcome(vec![(RecordKind::A, a("1.2.3.4"))]);
        let out = format_text("example.com", &oc, &Palette::off());
        assert!(out.contains("1 record"));
        assert!(!out.contains("1 records"));
    }

    #[test]
    fn dig_format_is_tab_separated() {
        let oc = outcome(vec![(RecordKind::A, a("1.2.3.4"))]);
        let out = format_dig("example.com", &oc);
        assert!(out.contains(";; ANSWER SECTION:"));
        assert!(out.contains("example.com.\t300\tIN\tA\t1.2.3.4"));
        assert!(out.contains(";; answered by"));
    }

    #[test]
    fn dig_format_handles_empty() {
        let oc = outcome(vec![]);
        let out = format_dig("nope.example", &oc);
        assert!(out.contains("(no records)"));
    }

    #[test]
    fn json_a_record_shape() {
        let oc = outcome(vec![(RecordKind::A, a("1.2.3.4"))]);
        let out = format_json("example.com", &oc);
        assert!(out.starts_with("{"));
        assert!(out.contains(r#""name":"example.com""#));
        assert!(out.contains(r#""server":"1.1.1.1:53/udp""#));
        assert!(out.contains(r#""duration_ms":42"#));
        assert!(out.contains(r#""count":1"#));
        assert!(out.contains(r#""type":"A""#));
        assert!(out.contains(r#""value":"1.2.3.4""#));
    }

    #[test]
    fn json_mx_record_includes_preference_and_exchange() {
        let oc = outcome(vec![(
            RecordKind::Mx,
            Record::Mx { preference: 10, exchange: "mx.example.com".into() },
        )]);
        let out = format_json("example.com", &oc);
        assert!(out.contains(r#""type":"MX""#));
        assert!(out.contains(r#""preference":10"#));
        assert!(out.contains(r#""exchange":"mx.example.com""#));
    }

    #[test]
    fn json_aaaa_record() {
        let oc = outcome(vec![(RecordKind::Aaaa, aaaa("2606:4700::1"))]);
        let out = format_json("example.com", &oc);
        assert!(out.contains(r#""type":"AAAA""#));
        assert!(out.contains("2606:4700::1"));
    }

    #[test]
    fn json_soa_includes_all_fields() {
        let oc = outcome(vec![(
            RecordKind::Soa,
            Record::Soa {
                mname: "ns.example.com".into(),
                rname: "hostmaster.example.com".into(),
                serial: 2024010101,
                refresh: 7200,
                retry: 3600,
                expire: 1209600,
                minimum: 3600,
            },
        )]);
        let out = format_json("example.com", &oc);
        assert!(out.contains(r#""mname":"ns.example.com""#));
        assert!(out.contains(r#""rname":"hostmaster.example.com""#));
        assert!(out.contains(r#""serial":2024010101"#));
        assert!(out.contains(r#""refresh":7200"#));
        assert!(out.contains(r#""minimum":3600"#));
    }

    #[test]
    fn json_escapes_quotes_and_backslashes_in_txt() {
        let oc = outcome(vec![(
            RecordKind::Txt,
            Record::Txt(r#"v=spf1 "include" \all"#.into()),
        )]);
        let out = format_json("example.com", &oc);
        assert!(out.contains(r#"\"include\""#));
        assert!(out.contains(r"\\all"));
    }

    #[test]
    fn json_empty_answers_array() {
        let oc = outcome(vec![]);
        let out = format_json("nope.example", &oc);
        assert!(out.contains(r#""count":0"#));
        assert!(out.contains(r#""answers":[]"#));
    }

    #[test]
    fn text_cname_and_ns_render_value() {
        let oc = outcome(vec![
            (RecordKind::Cname, Record::Cname("target.example.com".into())),
            (RecordKind::Ns, Record::Ns("ns1.example.com".into())),
        ]);
        let out = format_text("example.com", &oc, &Palette::off());
        assert!(out.contains("target.example.com"));
        assert!(out.contains("ns1.example.com"));
        assert!(out.contains("CNAME"));
        assert!(out.contains("NS"));
    }

    #[test]
    fn summary_line_singular_vs_plural() {
        let oc1 = outcome(vec![(RecordKind::A, a("1.1.1.1"))]);
        let oc2 = outcome(vec![
            (RecordKind::A, a("1.1.1.1")),
            (RecordKind::A, a("1.0.0.1")),
        ]);
        assert!(summary_line(&oc1).ends_with("1 record"));
        assert!(summary_line(&oc2).ends_with("2 records"));
    }

    #[test]
    fn duration_formats_ms_and_seconds() {
        assert_eq!(format_duration(Duration::from_millis(42)), "42 ms");
        assert_eq!(format_duration(Duration::from_millis(999)), "999 ms");
        assert_eq!(format_duration(Duration::from_millis(1500)), "1.50 s");
    }

    #[test]
    fn record_kind_expand_all_yields_seven() {
        let v = RecordKind::All.expand();
        assert_eq!(v.len(), 7);
        assert!(v.contains(&RecordKind::A));
        assert!(v.contains(&RecordKind::Aaaa));
        assert!(v.contains(&RecordKind::Mx));
        assert!(v.contains(&RecordKind::Txt));
        assert!(v.contains(&RecordKind::Cname));
        assert!(v.contains(&RecordKind::Ns));
        assert!(v.contains(&RecordKind::Soa));
    }

    #[test]
    fn record_kind_expand_single_yields_one() {
        assert_eq!(RecordKind::A.expand(), vec![RecordKind::A]);
        assert_eq!(RecordKind::Mx.expand(), vec![RecordKind::Mx]);
    }

    #[test]
    fn record_type_str_round_trip() {
        assert_eq!(Record::A(IpAddr::V4(Ipv4Addr::new(1,2,3,4))).type_str(), "A");
        assert_eq!(Record::Cname("x".into()).type_str(), "CNAME");
        assert_eq!(Record::Ns("x".into()).type_str(), "NS");
    }
}
