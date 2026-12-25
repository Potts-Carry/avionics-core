# avionics-core

The shared core of simulated avionics, in Rust: what several flight decks have in common, such as the
navigation data and its legs, the flight plan, the autopilot, the radios, the alerts and the maps. Each deck
keeps its own pages and words in its own repository:

- [Sim3X](https://github.com/luofang34/Sim3X): a touch display for a light single
- [Sim1000](https://github.com/SokolySystems/Sim1000): two displays with softkeys
- [Sim5000](https://github.com/luofang34/Sim5000): an integrated deck for a business jet

**In development, and for simulation only.** It is not approved for flight, navigation or training credit,
and must not be used for them. There is no code here yet: the parts come over from Sim3X one by one, the
navigation data types and legs first.

The core crates are to work without an operating system, a clock or a memory allocator; time, inputs and
random seeds come from the host, so that the same inputs always give the same flight.

## Licence

Copyright (C) 2026 Fang Luo. AGPL-3.0-or-later, see [LICENSE](LICENSE). It comes without any warranty.
