# TEME to LLA

## Flow

1. Convert UTC to TAI

    $$
    \begin{aligned}
        \text{UTC} - \text{TAI} = -37 \text{s} \\
        \text{TAI} = \text{UTC} + 37 \text{s}
    \end{aligned}
    $$

    Source: [Bulletin C 69] (as of 2025).

2. Convert TAI to TT

    $\text{TT} = \text{TAI} + 32.184 \text{s}$

```mermaid
flowchart LR
    A[TLE/OMM] -->|parse| ELEM[Orbital elements]
    ELEM --> Epoch
    Epoch --> UTC["JD (UTC)"]

    subgraph "Time scale conversion"
        UTC -->|"+ leap seconds"| TAI["JD (TAI)"]
        TAI -->|"+32.184 s"| TT["JD (TT)"]
    end

    UTC -->|"+DUT1"| UT1
    UT1 --> GMST
    GMST -->|construct| R[Rotation matrix]

    ELEM --> SGP4
    SGP4 -->|orbit propagation| TEME

    subgraph "Coordinate conversion"
        TEME -->|multiply| R
        R --> ECEF
        ECEF --> LLA
    end
```

[Bulletin C 69]: https://datacenter.iers.org/data/html/bulletinc-069.html

## Glossary

| Abbreviation | Name                               |
|--------------|------------------------------------|
| TEME         | True Equator Mean Equinox          |
| ECEF         | Earth Centered Earth Fixed         |
| LLA          | Latitude, Longitude, Altitude      |
| JD           | Julian Day                         |
| UTC          | Coordinated Universal Time         |
| TAI          | International Atomic Time          |
| TT           | Terrestrial Time                   |
| UT1          | Universal Time                     |
| GMST         | Greenwich Mean Sidereal Time       |
| TLE          | Two-Line Element Set               |
| OMM          | Orbit Mean-Elements Message        |
| SGP4         | Simplified General Perturbations 4 |

## See also

- <https://aa.usno.navy.mil/faq/GAST>.
