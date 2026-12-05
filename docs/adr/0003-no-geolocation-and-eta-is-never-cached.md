# No geolocation, and arrival predictions are never cached

We wanted the nearest stop automatically, but CoreLocation is not available to this kind
of program: a bare CLI binary asking for a location failed with `kCLErrorDomain error 1`
(denied) on the development machine, and macOS attributes the request to the hosting
terminal. Nearest-stop selection would need a signed, bundled GUI app, which the product
no longer is. So the **Stop** for a **Route** is chosen explicitly and remembered per
route, which is also what the trip actually needs 95% of the time.

Separately, the reference **Catalog** is cached for days, but an **ETA** is never cached,
replayed, or inferred: a stale arrival time is a wrong answer, and an inferred "last bus
departed" from missing data would be worse. No predictions means we say so and print the
timestamp of the fetch.

**Considered options**: IP-based positioning (city-level accuracy — useless at stop
granularity), WiFi SSID mapping (reading an SSID itself requires Location permission on
current macOS versions).
