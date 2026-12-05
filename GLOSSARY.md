# Hong Kong Bus Next-Arrival

A macOS tool for answering one question fast: when does *my* bus arrive at *my* stop.
This context is the shared language of the Hong Kong open-data bus world, which is
smaller and quirkier than it looks from the outside.

## Language

**Operator**:
A franchised company that runs buses and publishes its own arrival predictions —
KMB, LWB, or CTB in this project's scope.
_Avoid_: company, co, provider, agency

**Route**:
The number and name a rider recognises, such as `1A` or `E33`, in one **Direction**.
A route is not a path: several **Service types** of the same number exist.
_Avoid_: line, bus, journey

**Direction**:
Which way round a **Route** is being travelled, described by its origin and destination.
Hong Kong data encodes it as `O` / `I` (and occasionally `OI` / `IO`); a rider's
"towards Central" is a **Direction**.
_Avoid_: bound, dir, side, way

**Service type**:
A **Operator**-specific variant number of a **Route**, such as a short-working or
peak-only version. KMB and LWB number them `1`, `2`, …; CTB does not use them.
_Avoid_: variant, subtype, route type

**Stop**:
A physical boarding point with an **Operator**-issued id and a bilingual name.
The same pavement position can carry different ids per **Operator**.
_Avoid_: station, platform, point

**Seq**:
The 1-indexed position of a **Stop** within one **Route** + **Direction** +
**Service type**. Arrival predictions are matched to a stop by seq, not by name.
_Avoid_: order, index, position

**ETA**:
A single predicted arrival time for one **Route** at one **Stop**, as published by an
**Operator**. It is a timestamp, not a countdown, and it may be missing or absent
entirely even when the route is running.
_Avoid_: arrival time, next bus, countdown, timetable time

**Catalog**:
The locally cached network reference data — **Routes**, **Stops**, and the **Seq**
ordering that ties them together. It is not **ETA** data and does not change by the minute.
_Avoid_: database, route db, routeFareList, static data
