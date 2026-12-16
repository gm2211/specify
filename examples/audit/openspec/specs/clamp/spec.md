# Clamp

## Purpose

Constrain a numeric result to the supported range.

## Requirements

### Requirement: Clamp preserves the range

For each safe integer, clamp SHALL return zero for inputs below zero, ten for inputs above ten, and the original integer otherwise.

- Formal: none (the supplied Dafny lemma is an external audit input)

#### Scenario: Above the ceiling

- **WHEN** the input is eleven
- **THEN** clamp returns ten
