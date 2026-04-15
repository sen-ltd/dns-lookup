//! Clap CLI definition. Kept in its own module so `main.rs` stays short.

use clap::{Parser, ValueEnum};

#[derive(Parser, Debug)]
#[command(
    name = "dns-lookup",
    version,
    about = "A small, readable DNS lookup CLI — dig-lite over UDP, TCP, and DoH",
    long_about = "\
dns-lookup queries a DNS server for one or more record types and prints the
result in a human-readable text table, dig-style line format, or JSON.

By default it queries A records over UDP against your system resolver. Pick
a record type with --type, choose a transport with --protocol, or point at a
specific resolver with --resolver. Use --type ALL to query A, AAAA, MX, TXT,
CNAME, NS, and SOA in one go.

Examples:
  dns-lookup example.com
  dns-lookup example.com --type MX
  dns-lookup example.com --type ALL --format json
  dns-lookup example.com --resolver 1.1.1.1 --protocol https
"
)]
pub struct Cli {
    /// DNS name to look up (e.g. example.com).
    pub name: String,

    /// Record type to query.
    #[arg(long, value_enum, default_value_t = RecordKind::A)]
    pub r#type: RecordKind,

    /// Resolver address. Defaults to the system resolver.
    #[arg(long, value_name = "IP")]
    pub resolver: Option<String>,

    /// Output format.
    #[arg(long, value_enum, default_value_t = OutFormat::Text)]
    pub format: OutFormat,

    /// Per-query timeout in milliseconds.
    #[arg(long, default_value_t = 5000, value_name = "MS")]
    pub timeout_ms: u64,

    /// Transport protocol. `https` uses DNS-over-HTTPS (DoH).
    #[arg(long, value_enum, default_value_t = Protocol::Udp)]
    pub protocol: Protocol,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
#[clap(rename_all = "UPPER")]
pub enum RecordKind {
    A,
    Aaaa,
    Mx,
    Txt,
    Cname,
    Ns,
    Soa,
    All,
}

impl RecordKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            RecordKind::A => "A",
            RecordKind::Aaaa => "AAAA",
            RecordKind::Mx => "MX",
            RecordKind::Txt => "TXT",
            RecordKind::Cname => "CNAME",
            RecordKind::Ns => "NS",
            RecordKind::Soa => "SOA",
            RecordKind::All => "ALL",
        }
    }

    /// Expand `ALL` into the concrete set we query in that mode.
    pub fn expand(&self) -> Vec<RecordKind> {
        match self {
            RecordKind::All => vec![
                RecordKind::A,
                RecordKind::Aaaa,
                RecordKind::Mx,
                RecordKind::Txt,
                RecordKind::Cname,
                RecordKind::Ns,
                RecordKind::Soa,
            ],
            other => vec![*other],
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
#[clap(rename_all = "lower")]
pub enum OutFormat {
    Text,
    Json,
    Dig,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
#[clap(rename_all = "lower")]
pub enum Protocol {
    Udp,
    Tcp,
    Https,
}
