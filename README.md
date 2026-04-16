# dns-lookup

A small, readable DNS lookup CLI in Rust. `dig`-lite over UDP, TCP, and DNS-over-HTTPS.

`dig` is the standard but its output is cryptic, `nslookup` is obsolete, and `host` is too terse for anything beyond an A record. `dns-lookup` is a tiny Rust CLI that does A / AAAA / MX / TXT / CNAME / NS / SOA queries with readable output, lets you point at any resolver, falls back between transports, and prints JSON when you need to script against it.

Built on [hickory-resolver](https://github.com/hickory-dns/hickory-dns) (the pure-Rust DNS stack formerly known as trust-dns) and `tokio`. ~500 lines of Rust across five files, three production dependencies.

## Quickstart

```sh
# A records (default)
dns-lookup example.com

# Mail servers
dns-lookup example.com --type MX

# Everything we know about, in one shot
dns-lookup example.com --type ALL

# Use Cloudflare's resolver
dns-lookup example.com --resolver 1.1.1.1

# DoH against the system resolver list
dns-lookup example.com --protocol https

# Machine-readable
dns-lookup example.com --type ALL --format json | jq .
```

Or with Docker:

```sh
docker run --rm ghcr.io/sen-ltd/dns-lookup example.com --type MX
```

## Output formats

`--format text` (default) groups records by type and dims the name:

```
A  example.com
  93.184.216.34

MX  example.com
  10 mail.example.com
  20 mail2.example.com

answered by cloudflare/udp in 23 ms, 3 records
```

`--format dig` mimics the answer section of `dig`:

```
;; ANSWER SECTION:
example.com.    300     IN      A       93.184.216.34

;; answered by cloudflare/udp in 23 ms, 1 record
```

`--format json` for scripting:

```json
{"name":"example.com","server":"cloudflare/udp","duration_ms":23,"count":1,"answers":[{"type":"A","value":"93.184.216.34"}]}
```

## Flags

| Flag | Description | Default |
|------|-------------|---------|
| `<name>` | DNS name to look up | required |
| `--type` | `A`, `AAAA`, `MX`, `TXT`, `CNAME`, `NS`, `SOA`, `ALL` | `A` |
| `--resolver` | Resolver IP, e.g. `1.1.1.1` | system / cloudflare |
| `--format` | `text`, `json`, `dig` | `text` |
| `--timeout-ms` | Per-query timeout (ms) | `5000` |
| `--protocol` | `udp`, `tcp`, `https` | `udp` |

## Exit codes

| Code | Meaning |
|------|---------|
| `0` | Query succeeded and returned at least one record |
| `1` | NXDOMAIN or NoData (query worked, nothing to return) |
| `2` | Bad arguments or network/protocol error |

This is friendly for shell scripting:

```sh
if dns-lookup myservice.internal --type A > /dev/null; then
  echo "still resolving"
fi
```

## Build

```sh
cargo build --release
./target/release/dns-lookup example.com
```

Or Docker:

```sh
docker build -t dns-lookup .
docker run --rm dns-lookup example.com --type MX
```

The release profile is `strip + lto + codegen-units=1 + opt-level="z" + panic="abort"` and the runtime image is `alpine:3.20` with a non-root user — total image size is around 15 MB.

## Tests

```sh
cargo test                # offline (formatter + CLI argv tests)
cargo test -- --ignored   # network tests against public DNS
```

## Limitations

- No DNSSEC validation. If you need that, use `dig +sigchase` or `delv`.
- No reverse DNS (`-x`) in v1.
- DoH against an arbitrary IP needs a TLS server name we don't have, so `--resolver IP --protocol https` falls back to TCP/53. Use `--protocol https` without `--resolver` for real DoH against Cloudflare.
- No EDNS Client Subnet, no `+trace`, no zone transfers.

## License

MIT.

<!-- sen-publish:links -->
## Links

- 📝 記事: https://sen.ltd/portfolio/articles/dns-lookup/
- 📝 dev.to: https://dev.to/sendotltd/writing-dig-in-500-lines-of-rust-with-hickory-resolver-the-trust-dns-successor-32dm
<!-- /sen-publish:links -->
