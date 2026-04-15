//! Hickory wrapper. The rest of the program never imports hickory directly —
//! it consumes the `Record` enum here, which is a flat, owned, hickory-free
//! data type that the formatter and tests can construct freely.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use hickory_resolver::config::{
    NameServerConfig, Protocol as HProtocol, ResolverConfig, ResolverOpts,
};
use hickory_resolver::proto::rr::RecordType;
use hickory_resolver::TokioAsyncResolver;

use crate::cli::{Protocol, RecordKind};

/// Owned, hickory-free representation of one DNS answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Record {
    A(IpAddr),
    Aaaa(IpAddr),
    Mx { preference: u16, exchange: String },
    Txt(String),
    Cname(String),
    Ns(String),
    Soa {
        mname: String,
        rname: String,
        serial: u32,
        refresh: i32,
        retry: i32,
        expire: i32,
        minimum: u32,
    },
}

impl Record {
    /// The RR type name (`"A"`, `"MX"`, …) for this record.
    pub fn type_str(&self) -> &'static str {
        match self {
            Record::A(_) => "A",
            Record::Aaaa(_) => "AAAA",
            Record::Mx { .. } => "MX",
            Record::Txt(_) => "TXT",
            Record::Cname(_) => "CNAME",
            Record::Ns(_) => "NS",
            Record::Soa { .. } => "SOA",
        }
    }

    /// rdata as a single line of plain text — the right column of the text
    /// table and the `RDATA` field in dig format.
    pub fn rdata_str(&self) -> String {
        match self {
            Record::A(ip) | Record::Aaaa(ip) => ip.to_string(),
            Record::Mx { preference, exchange } => format!("{preference} {exchange}"),
            Record::Txt(s) => format!("\"{s}\""),
            Record::Cname(s) | Record::Ns(s) => s.clone(),
            Record::Soa {
                mname,
                rname,
                serial,
                refresh,
                retry,
                expire,
                minimum,
            } => format!("{mname} {rname} {serial} {refresh} {retry} {expire} {minimum}"),
        }
    }
}

/// Result of one logical lookup (one `--type` value, possibly `ALL`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LookupOutcome {
    pub records: Vec<(RecordKind, Record)>,
    pub server: String,
    pub duration: Duration,
}

/// Build a hickory resolver from our CLI options. Pure config translation —
/// no network here.
pub fn build_resolver(
    resolver: Option<&str>,
    protocol: Protocol,
    timeout: Duration,
) -> Result<(TokioAsyncResolver, String), String> {
    let mut opts = ResolverOpts::default();
    opts.timeout = timeout;
    opts.attempts = 1;

    let (config, label) = if let Some(addr) = resolver {
        let ip: IpAddr = addr
            .parse()
            .map_err(|_| format!("--resolver: not an IP address: {addr}"))?;
        // DoH against a raw IP needs a known TLS server name we don't have,
        // so for `--resolver IP --protocol https` we fall back to TCP/53 and
        // surface that in the label. The article explains why.
        let (port, hproto, used_label) = match protocol {
            Protocol::Udp => (53u16, HProtocol::Udp, "udp"),
            Protocol::Tcp => (53u16, HProtocol::Tcp, "tcp"),
            Protocol::Https => (53u16, HProtocol::Tcp, "tcp(doh-fallback)"),
        };
        let socket = SocketAddr::new(ip, port);
        let mut cfg = ResolverConfig::new();
        cfg.add_name_server(NameServerConfig {
            socket_addr: socket,
            protocol: hproto,
            tls_dns_name: None,
            tls_config: None,
            trust_negative_responses: true,
            bind_addr: None,
        });
        let label = format!("{addr}:{port}/{used_label}");
        (cfg, label)
    } else {
        // No explicit resolver: pick a known good public set so the
        // protocol flag is honored without fighting /etc/resolv.conf.
        let cfg = match protocol {
            Protocol::Https => ResolverConfig::cloudflare_https(),
            Protocol::Tcp => ResolverConfig::cloudflare(),
            Protocol::Udp => ResolverConfig::cloudflare(),
        };
        let label = format!("cloudflare/{}", protocol_label(protocol));
        (cfg, label)
    };

    let r = TokioAsyncResolver::tokio(config, opts);
    Ok((r, label))
}

fn protocol_label(p: Protocol) -> &'static str {
    match p {
        Protocol::Udp => "udp",
        Protocol::Tcp => "tcp",
        Protocol::Https => "https",
    }
}

/// Map our `RecordKind` to hickory's `RecordType`. Panics on `All` —
/// callers are expected to expand that first.
pub fn to_hickory(kind: RecordKind) -> RecordType {
    match kind {
        RecordKind::A => RecordType::A,
        RecordKind::Aaaa => RecordType::AAAA,
        RecordKind::Mx => RecordType::MX,
        RecordKind::Txt => RecordType::TXT,
        RecordKind::Cname => RecordType::CNAME,
        RecordKind::Ns => RecordType::NS,
        RecordKind::Soa => RecordType::SOA,
        RecordKind::All => panic!("RecordKind::All must be expanded before to_hickory"),
    }
}

/// Run the actual queries. This is the only function in the program that
/// touches the network. Errors that look like NXDOMAIN/NoData are returned
/// as `Ok` with an empty record list — that's a successful query that found
/// nothing, which the exit-code logic distinguishes from real I/O failure.
pub async fn lookup(
    resolver: &TokioAsyncResolver,
    name: &str,
    kinds: &[RecordKind],
) -> Result<Vec<(RecordKind, Record)>, String> {
    use hickory_resolver::error::ResolveErrorKind;

    let mut out: Vec<(RecordKind, Record)> = Vec::new();

    for kind in kinds {
        let rtype = to_hickory(*kind);
        match resolver.lookup(name, rtype).await {
            Ok(answer) => {
                for r in answer.iter() {
                    if let Some(rec) = decode_rdata(r) {
                        out.push((*kind, rec));
                    }
                }
            }
            Err(e) => match e.kind() {
                ResolveErrorKind::NoRecordsFound { .. } => {
                    // empty result: not an error, just nothing to add
                }
                _ => return Err(format!("{kind:?} lookup failed: {e}", kind = kind.as_str())),
            },
        }
    }

    Ok(out)
}

/// Convert one hickory `RData` into our flat `Record` enum.
pub fn decode_rdata(rdata: &hickory_resolver::proto::rr::RData) -> Option<Record> {
    use hickory_resolver::proto::rr::RData;
    match rdata {
        RData::A(a) => Some(Record::A(IpAddr::V4(a.0))),
        RData::AAAA(a) => Some(Record::Aaaa(IpAddr::V6(a.0))),
        RData::MX(mx) => Some(Record::Mx {
            preference: mx.preference(),
            exchange: mx.exchange().to_utf8(),
        }),
        RData::TXT(txt) => {
            // TXT can hold multiple strings per record; join them.
            let joined = txt
                .txt_data()
                .iter()
                .map(|b| String::from_utf8_lossy(b).to_string())
                .collect::<Vec<_>>()
                .join("");
            Some(Record::Txt(joined))
        }
        RData::CNAME(name) => Some(Record::Cname(name.0.to_utf8())),
        RData::NS(name) => Some(Record::Ns(name.0.to_utf8())),
        RData::SOA(soa) => Some(Record::Soa {
            mname: soa.mname().to_utf8(),
            rname: soa.rname().to_utf8(),
            serial: soa.serial(),
            refresh: soa.refresh(),
            retry: soa.retry(),
            expire: soa.expire(),
            minimum: soa.minimum(),
        }),
        _ => None,
    }
}
