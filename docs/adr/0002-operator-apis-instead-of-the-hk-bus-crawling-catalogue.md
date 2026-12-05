# Fetch operator reference data directly instead of the hk-bus-crawling snapshot

The `hk-bus-crawling` catalogue used by the mobile app is 8,191,688 bytes for 3,748
routes and 15,312 stops, and comes in through the GPL-3.0 `hk-bus-eta` package. We only
need three operators, and the operator APIs already expose what the catalogue is made
of: the KMB API serves LWB as well (**verified**: `E33` returns on
`data.etabus.gov.hk`), giving 6,746 stops (1.05 MB) and 1,574 routes (~200 KB), while CTB
contributes 409 routes (112 KB) plus a per-stop lookup. So we read the operator APIs,
cache the result for 7 days under `~/.cache/hkbus/`, and resolve a **Route** to its
ordered **Stops** on demand (`route-stop/1A/outbound/1` is 2,991 bytes for 35 stops).

**Consequences**: we own two adapters and their quirks instead of one `fetchEtas` call;
in exchange the first run downloads ~1.16 MB, nothing is GPL-encumbered, and route
search covers exactly the operators we support. We also give up service-hours data, so
we can never claim "last bus departed" — see the empty-ETA behaviour.
